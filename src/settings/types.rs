use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseBackend {
    #[default]
    Supabase,
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub backend: DatabaseBackend,
    pub workspace_id: Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EncryptionContext {
    pub version: u32,
    pub identity: Identity,
    pub kind: String,
}
impl EncryptionContext {
    pub fn new(identity: Identity, kind: &str) -> Self {
        Self {
            version: 1,
            identity,
            kind: kind.into(),
        }
    }
}
