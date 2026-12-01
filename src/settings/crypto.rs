use super::types::EncryptionContext;
use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

pub const MAX_SETTINGS_BYTES: usize = 4_000_000;
#[derive(Clone)]
pub struct MasterKey(Zeroizing<[u8; 32]>);
impl MasterKey {
    pub fn generate() -> Result<Self> {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(bytes.as_mut())
            .map_err(|_| anyhow::anyhow!("secure entropy unavailable"))?;
        Ok(Self(bytes))
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() == 32, "invalid encryption key");
        let mut key = Zeroizing::new([0; 32]);
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }
    pub fn bytes(&self) -> &[u8] {
        self.0.as_slice()
    }
    pub fn id(&self) -> String {
        format!("{:x}", Sha256::digest(self.bytes()))
    }
    pub fn seal(&self, context: &EncryptionContext, plaintext: &[u8]) -> Result<Envelope> {
        ensure!(
            plaintext.len() <= MAX_SETTINGS_BYTES
                && context.version == 1
                && context.kind.len() <= 64,
            "invalid settings payload"
        );
        let mut nonce = [0; 24];
        getrandom::fill(&mut nonce).map_err(|_| anyhow::anyhow!("secure entropy unavailable"))?;
        let cipher = XChaCha20Poly1305::new_from_slice(self.bytes())
            .map_err(|_| anyhow::anyhow!("invalid encryption key"))?;
        let aad = serde_json::to_vec(context)?;
        let ciphertext = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow::anyhow!("settings encryption failed"))?;
        Ok(Envelope {
            context: context.clone(),
            key_id: self.id(),
            nonce: STANDARD.encode(nonce),
            ciphertext: STANDARD.encode(ciphertext),
        })
    }
    pub fn open(
        &self,
        expected: &EncryptionContext,
        envelope: &Envelope,
    ) -> Result<Zeroizing<Vec<u8>>> {
        ensure!(
            envelope.context == *expected && expected.version == 1 && envelope.key_id == self.id(),
            "settings identity or key mismatch"
        );
        ensure!(
            envelope.nonce.len() == 32
                && envelope.ciphertext.len() <= (MAX_SETTINGS_BYTES + 16).div_ceil(3) * 4,
            "invalid settings envelope"
        );
        let nonce = STANDARD.decode(&envelope.nonce)?;
        let ciphertext = STANDARD.decode(&envelope.ciphertext)?;
        ensure!(nonce.len() == 24, "invalid settings nonce");
        let nonce: [u8; 24] = nonce
            .try_into()
            .map_err(|_| anyhow::anyhow!("invalid settings nonce"))?;
        let cipher = XChaCha20Poly1305::new_from_slice(self.bytes())
            .map_err(|_| anyhow::anyhow!("invalid encryption key"))?;
        let aad = serde_json::to_vec(expected)?;
        Ok(Zeroizing::new(
            cipher
                .decrypt(
                    &XNonce::from(nonce),
                    Payload {
                        msg: &ciphertext,
                        aad: &aad,
                    },
                )
                .map_err(|_| anyhow::anyhow!("settings authentication failed"))?,
        ))
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub context: EncryptionContext,
    pub key_id: String,
    pub nonce: String,
    pub ciphertext: String,
}
