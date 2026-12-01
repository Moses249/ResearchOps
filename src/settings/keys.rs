use super::crypto::MasterKey;
use anyhow::{ensure, Context, Result};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

#[derive(Clone)]
pub enum KeyLocation {
    File(PathBuf),
    #[cfg(windows)]
    Windows(String),
}
impl KeyLocation {
    pub fn for_journal(journal: &Path) -> Self {
        if let Some(file) = std::env::var_os("RESEARCHOPS_KEY_FILE") {
            return Self::File(file.into());
        }
        #[cfg(windows)]
        {
            let absolute = std::path::absolute(journal).unwrap_or_else(|_| journal.into());
            Self::Windows(crate::engine::hash(&absolute.to_string_lossy()))
        }
        #[cfg(not(windows))]
        {
            Self::File(journal.with_extension("settings.key"))
        }
    }
    pub fn read(&self) -> Result<MasterKey> {
        match self {
            Self::File(path) => {
                let meta = std::fs::symlink_metadata(path).context("settings key unavailable")?;
                ensure!(
                    meta.is_file() && !meta.file_type().is_symlink() && meta.len() == 32,
                    "invalid settings key file"
                );
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    ensure!(
                        meta.permissions().mode() & 0o077 == 0,
                        "settings key permissions are too broad"
                    );
                }
                let bytes = Zeroizing::new(std::fs::read(path)?);
                MasterKey::from_bytes(&bytes)
            }
            #[cfg(windows)]
            Self::Windows(scope) => {
                let bytes = Zeroizing::new(
                    keyring::Entry::new("ResearchOps", scope)?
                        .get_secret()
                        .map_err(|_| anyhow::anyhow!("settings key unavailable"))?,
                );
                MasterKey::from_bytes(&bytes)
            }
        }
    }
    pub fn initialize(&self, bootstrap: &Path) -> Result<MasterKey> {
        if let Ok(key) = self.read() {
            return Ok(key);
        }
        ensure!(
            !bootstrap.exists(),
            "saved settings require the original key; restore key backup"
        );
        match self {
            Self::File(path) => {
                ensure!(
                    !path.exists(),
                    "existing settings key is invalid; do not replace it"
                );
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let key = MasterKey::generate()?;
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(path)?;
                file.write_all(key.bytes())?;
                file.sync_all()?;
                self.read()
            }
            #[cfg(windows)]
            Self::Windows(scope) => {
                let entry = keyring::Entry::new("ResearchOps", scope)?;
                ensure!(
                    matches!(entry.get_secret(), Err(keyring::Error::NoEntry)),
                    "existing settings key is unavailable; do not replace it"
                );
                let key = MasterKey::generate()?;
                entry
                    .set_secret(key.bytes())
                    .map_err(|_| anyhow::anyhow!("secure settings key storage failed"))?;
                self.read()
            }
        }
    }
}
