use super::{
    bootstrap::{Bootstrap, BootstrapFile},
    crypto::{Envelope, MasterKey},
    keys::KeyLocation,
    postgres::{self, SettingsStore},
    types::{EncryptionContext, Identity},
};
use crate::{
    job_research::{
        delivery::SavedGoogle,
        profile::{DatabaseConfig, JobProfile},
    },
    provider::ConnectionConfig,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use uuid::Uuid;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedConnections {
    pub profile: Option<JobProfile>,
    pub database: Option<DatabaseConfig>,
    pub search_key: Option<String>,
    pub model: Option<ConnectionConfig>,
    pub google: Option<SavedGoogle>,
}
struct Active {
    bootstrap: Bootstrap,
    store: SettingsStore,
    revision: i64,
    saved: SavedConnections,
}
pub struct SettingsService {
    file: BootstrapFile,
    keys: KeyLocation,
    active: Option<Active>,
    restored: bool,
    failed: bool,
    pending: Option<Pending>,
}
struct Pending {
    identity: Identity,
    hash: String,
    expected: i64,
    attempt: Uuid,
    envelope: Envelope,
}
impl SettingsService {
    pub fn new(path: &Path) -> Self {
        Self::with_key(path, KeyLocation::for_journal(path))
    }
    pub fn with_key(path: &Path, keys: KeyLocation) -> Self {
        Self {
            file: BootstrapFile::for_journal(path),
            keys,
            active: None,
            restored: false,
            failed: false,
            pending: None,
        }
    }
    pub fn enabled(&self) -> bool {
        self.active.is_some()
    }
    pub fn status(&self) -> Value {
        json!({"saved":self.active.is_some(),"restored":self.restored,"restore_failed":self.failed,"bootstrap_present":self.file.0.exists(),"key_ready":self.keys.read().is_ok(),"identity":self.active.as_ref().map(|a|&a.bootstrap.identity),"revision":self.active.as_ref().map(|a|a.revision)})
    }
    pub fn note_failure(&mut self) {
        self.failed = true;
    }
    fn target_file(&self, id: Uuid) -> BootstrapFile {
        BootstrapFile(self.file.0.with_file_name(format!(
                "{}.workspace-{id}.enc",
                self.file
                    .0
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            )))
    }
    pub fn targets(&self) -> Result<Vec<Bootstrap>> {
        let key = self.keys.read()?;
        let parent = self
            .file
            .0
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let prefix = format!(
            "{}.workspace-",
            self.file
                .0
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let mut targets = Vec::new();
        if !parent.exists() {
            return Ok(targets);
        }
        for entry in std::fs::read_dir(parent)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(id) = name
                .strip_prefix(&prefix)
                .and_then(|s| s.strip_suffix(".enc"))
                .and_then(|s| Uuid::parse_str(s).ok())
            {
                ensure!(targets.len() < 100, "too many saved workspaces");
                if let Some(target) = self.target_file(id).load(&key)? {
                    ensure!(
                        target.identity.workspace_id == id,
                        "workspace pointer mismatch"
                    );
                    targets.push(target);
                }
            }
        }
        Ok(targets)
    }
    fn target(saved: &SavedConnections) -> Result<Bootstrap> {
        let profile = saved
            .profile
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("private profile required"))?;
        profile.validate()?;
        let database = saved
            .database
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("database configuration required"))?;
        ensure!(profile.schema == database.schema, "profile schema mismatch");
        let workspace_id = database
            .workspace_id
            .ok_or_else(|| anyhow::anyhow!("workspace identity required"))?;
        Ok(Bootstrap {
            identity: Identity {
                backend: database.backend,
                workspace_id,
            },
            database: database.clone(),
            project_ref: profile.project_ref.clone(),
        })
    }
    /// A reviewed, explicit action. Does not switch the active connection or save secrets.
    pub async fn initialize(&self, saved: &SavedConnections) -> Result<()> {
        self.ensure_key_recoverable()?;
        let target = Self::target(saved)?;
        let pool = postgres::connect(&target.database, &target.project_ref).await?;
        SettingsStore::new(pool).initialize().await?;
        self.keys.initialize(&self.file.0)?;
        Ok(())
    }
    pub async fn restore(&mut self) -> Result<Option<SavedConnections>> {
        self.restore_checked(|_| Ok(())).await
    }
    pub async fn restore_checked(
        &mut self,
        check: impl FnOnce(&SavedConnections) -> Result<()>,
    ) -> Result<Option<SavedConnections>> {
        if !self.file.0.exists() {
            return Ok(None);
        }
        let key = self.keys.read()?;
        let bootstrap = self
            .file
            .load(&key)?
            .ok_or_else(|| anyhow::anyhow!("bootstrap missing"))?;
        self.restore_target(bootstrap, check, false).await.map(Some)
    }
    pub async fn select_checked(
        &mut self,
        identity: &Identity,
        check: impl FnOnce(&SavedConnections) -> Result<()>,
    ) -> Result<SavedConnections> {
        let key = self.keys.read()?;
        let target = self
            .target_file(identity.workspace_id)
            .load(&key)?
            .ok_or_else(|| anyhow::anyhow!("saved workspace missing"))?;
        ensure!(target.identity == *identity, "workspace backend mismatch");
        self.restore_target(target, check, true).await
    }
    async fn restore_target(
        &mut self,
        bootstrap: Bootstrap,
        check: impl FnOnce(&SavedConnections) -> Result<()>,
        write_pointer: bool,
    ) -> Result<SavedConnections> {
        let key = self.keys.read()?;
        let store = SettingsStore::new(
            postgres::connect(&bootstrap.database, &bootstrap.project_ref).await?,
        );
        let (revision, envelope) = store
            .read(&bootstrap.identity)
            .await?
            .ok_or_else(|| anyhow::anyhow!("settings missing"))?;
        let context = EncryptionContext::new(bootstrap.identity.clone(), "connections");
        let bytes = key.open(&context, &envelope)?;
        let saved: SavedConnections = serde_json::from_slice(&bytes)?;
        let target = Self::target(&saved)?;
        ensure!(
            serde_json::to_value(&target)? == serde_json::to_value(&bootstrap)?,
            "saved connection scope mismatch"
        );
        if let Some(config) = &saved.model {
            crate::provider::Provider::new(config.clone())?;
        }
        if let Some(config) = &saved.google {
            crate::job_research::delivery::Gmail::restore(config.clone())?;
        }
        check(&saved)?;
        if write_pointer {
            self.file.save(&key, &bootstrap)?;
        }
        self.active = Some(Active {
            bootstrap,
            store,
            revision,
            saved: saved.clone(),
        });
        self.restored = true;
        self.failed = false;
        self.pending = None;
        Ok(saved)
    }
    pub async fn save(&mut self, saved: &SavedConnections) -> Result<()> {
        let bootstrap = Self::target(saved)?;
        let key = self.keys.read()?;
        let store = SettingsStore::new(
            postgres::connect(&bootstrap.database, &bootstrap.project_ref).await?,
        );
        store.verify().await?;
        let expected = self
            .active
            .as_ref()
            .filter(|a| a.bootstrap.identity == bootstrap.identity)
            .map(|a| a.revision)
            .unwrap_or(0);
        let context = EncryptionContext::new(bootstrap.identity.clone(), "connections");
        let plaintext = zeroize::Zeroizing::new(serde_json::to_vec(saved)?);
        let hash = crate::engine::hash(&String::from_utf8_lossy(&plaintext));
        if let Some(pending) = &self.pending {
            ensure!(
                pending.identity == bootstrap.identity
                    && pending.hash == hash
                    && pending.expected == expected,
                "resolve the pending settings save before changing it"
            );
        } else {
            self.pending = Some(Pending {
                identity: bootstrap.identity.clone(),
                hash,
                expected,
                attempt: Uuid::new_v4(),
                envelope: key.seal(&context, &plaintext)?,
            });
        }
        let pending = self.pending.as_ref().unwrap();
        // Non-active encrypted recovery intent; active bootstrap changes only after remote readback.
        self.target_file(bootstrap.identity.workspace_id)
            .save(&key, &bootstrap)?;
        let revision = store
            .save(
                &bootstrap.identity,
                expected,
                pending.attempt,
                &pending.envelope,
            )
            .await?;
        self.file.save(&key, &bootstrap)?;
        self.active = Some(Active {
            bootstrap,
            store,
            revision,
            saved: saved.clone(),
        });
        self.restored = false;
        self.failed = false;
        self.pending = None;
        Ok(())
    }
    pub async fn persist(&mut self, saved: &SavedConnections) -> Result<()> {
        if self.active.is_some() {
            self.save(saved).await?;
        }
        Ok(())
    }
    pub async fn update_model(&mut self, model: Option<ConnectionConfig>) -> Result<()> {
        if let Some(active) = &self.active {
            let mut saved = active.saved.clone();
            saved.model = model;
            self.save(&saved).await?;
        }
        Ok(())
    }
    pub async fn forget(&mut self) -> Result<()> {
        ensure!(
            !self.file.0.exists() || self.active.is_some(),
            "restore settings before forgetting remote secrets"
        );
        if let Some(active) = &self.active {
            active
                .store
                .forget(&active.bootstrap.identity, active.revision)
                .await?;
            self.target_file(active.bootstrap.identity.workspace_id)
                .forget()?;
        }
        self.file.forget()?;
        self.active = None;
        self.restored = false;
        self.failed = false;
        Ok(())
    }
    pub fn initialize_key(path: &Path) -> Result<MasterKey> {
        let service = Self::new(path);
        service.ensure_key_recoverable()?;
        service.keys.initialize(&service.file.0)
    }
    fn ensure_key_recoverable(&self) -> Result<()> {
        if self.keys.read().is_ok() {
            return Ok(());
        }
        let parent = self
            .file
            .0
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let prefix = format!(
            "{}.workspace-",
            self.file
                .0
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        if parent.exists() {
            for entry in std::fs::read_dir(parent)? {
                ensure!(
                    !entry?.file_name().to_string_lossy().starts_with(&prefix),
                    "encrypted workspace references require the original key"
                );
            }
        }
        ensure!(
            !self.file.0.exists(),
            "saved settings require the original key"
        );
        Ok(())
    }
}
