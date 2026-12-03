use super::{
    crypto::{Envelope, MasterKey, MAX_SETTINGS_BYTES},
    types::{EncryptionContext, Identity},
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone)]
pub struct BootstrapFile(pub PathBuf);
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bootstrap {
    pub identity: Identity,
    pub database: crate::job_research::profile::DatabaseConfig,
    pub project_ref: String,
}
impl BootstrapFile {
    pub fn for_journal(path: &Path) -> Self {
        Self(path.with_extension("settings-bootstrap.enc"))
    }
    pub fn load(&self, key: &MasterKey) -> Result<Option<Bootstrap>> {
        if !self.0.exists() {
            return Ok(None);
        }
        let meta = std::fs::symlink_metadata(&self.0)?;
        ensure!(
            meta.is_file()
                && !meta.file_type().is_symlink()
                && meta.len() <= MAX_SETTINGS_BYTES as u64,
            "invalid bootstrap file"
        );
        let envelope: Envelope = serde_json::from_slice(&std::fs::read(&self.0)?)?;
        ensure!(
            envelope.context.kind == "bootstrap",
            "invalid bootstrap kind"
        );
        let bytes = key.open(&envelope.context, &envelope)?;
        let value: Bootstrap = serde_json::from_slice(&bytes)?;
        ensure!(
            value.identity == envelope.context.identity,
            "bootstrap identity mismatch"
        );
        Ok(Some(value))
    }
    pub fn save(&self, key: &MasterKey, value: &Bootstrap) -> Result<()> {
        let context = EncryptionContext::new(value.identity.clone(), "bootstrap");
        let plaintext = zeroize::Zeroizing::new(serde_json::to_vec(value)?);
        let envelope = key.seal(&context, &plaintext)?;
        let parent = self
            .0
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;
        let temporary = parent.join(format!(".settings-{}.tmp", Uuid::new_v4()));
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = (|| {
            let mut file = options.open(&temporary)?;
            file.write_all(&serde_json::to_vec(&envelope)?)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temporary, &self.0)?;
            ensure!(
                self.load(key)?.is_some_and(
                    |v| v.identity == value.identity && v.database.url == value.database.url
                ),
                "bootstrap readback mismatch"
            );
            Ok(())
        })();
        if temporary.exists() {
            let _ = std::fs::remove_file(temporary);
        }
        result
    }
    pub fn forget(&self) -> Result<()> {
        if self.0.exists() {
            std::fs::remove_file(&self.0)?;
        }
        Ok(())
    }
}
