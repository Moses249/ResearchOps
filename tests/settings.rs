use researchops::{
    job_research::profile::DatabaseConfig,
    settings::{
        bootstrap::{Bootstrap, BootstrapFile},
        crypto::MasterKey,
        keys::KeyLocation,
        postgres::connect_options,
        types::{DatabaseBackend, EncryptionContext, Identity},
    },
};
use uuid::Uuid;

#[test]
fn bundled_supabase_ca_matches_the_vendor_root_fingerprint() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use sha2::{Digest, Sha256};
    let pem = include_str!("../src/settings/supabase-root-2021.crt");
    assert!(!pem.contains("PRIVATE KEY"));
    let encoded = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect::<String>();
    let der = STANDARD.decode(encoded).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(der)),
        "807025ad50d4ed219d2c9c7d299c004f824eb00cf7f65afef607d07b72e6cafa"
    );
}

fn identity() -> Identity {
    Identity {
        backend: DatabaseBackend::Supabase,
        workspace_id: Uuid::new_v4(),
    }
}
#[test]
fn encryption_authenticates_identity_version_nonce_and_ciphertext() {
    let key = MasterKey::generate().unwrap();
    let context = EncryptionContext::new(identity(), "connections");
    let a = key.seal(&context, b"private-canary").unwrap();
    let b = key.seal(&context, b"private-canary").unwrap();
    assert_ne!(a.nonce, b.nonce);
    assert_eq!(&*key.open(&context, &a).unwrap(), b"private-canary");
    assert!(!serde_json::to_string(&a)
        .unwrap()
        .contains("private-canary"));
    assert!(MasterKey::generate().unwrap().open(&context, &a).is_err());
    let mut changed = context.clone();
    changed.identity.workspace_id = Uuid::new_v4();
    assert!(key.open(&changed, &a).is_err());
    changed = context.clone();
    changed.identity.backend = DatabaseBackend::Local;
    assert!(key.open(&changed, &a).is_err());
    changed = context.clone();
    changed.kind = "bootstrap".into();
    assert!(key.open(&changed, &a).is_err());
    let mut tampered = a.clone();
    tampered.ciphertext.replace_range(0..1, "!");
    assert!(key.open(&context, &tampered).is_err());
    tampered = a;
    tampered.context.version = 2;
    assert!(key.open(&context, &tampered).is_err());
}
#[test]
fn bootstrap_replaces_ciphertext_and_refuses_key_loss() {
    let dir = tempfile::tempdir().unwrap();
    let file = BootstrapFile(dir.path().join("bootstrap.enc"));
    let keys = KeyLocation::File(dir.path().join("separate-key/key"));
    let key = keys.initialize(&file.0).unwrap();
    let db:DatabaseConfig=serde_json::from_value(serde_json::json!({"url":"postgres://user:private-canary@db.abcdefghijklmnopqrst.supabase.co/postgres","schema":"archive"})).unwrap();
    assert_eq!(db.backend, DatabaseBackend::Supabase);
    let mut value = Bootstrap {
        identity: identity(),
        database: db,
        project_ref: "abcdefghijklmnopqrst".into(),
    };
    file.save(&key, &value).unwrap();
    assert!(!std::fs::read_to_string(&file.0)
        .unwrap()
        .contains("private-canary"));
    value.database.url.push_str("?application_name=changed");
    file.save(&key, &value).unwrap();
    assert_eq!(
        file.load(&key).unwrap().unwrap().database.url,
        value.database.url
    );
    std::fs::remove_file(dir.path().join("separate-key/key")).unwrap();
    assert!(keys.initialize(&file.0).is_err());
    assert!(file.0.exists());
    file.forget().unwrap();
    assert!(file.load(&key).unwrap().is_none());
}
#[test]
fn backend_policy_preserves_supabase_tls_and_limits_local_hosts() {
    let mut db:DatabaseConfig=serde_json::from_value(serde_json::json!({"url":"postgres://user:secret@db.abcdefghijklmnopqrst.supabase.co/postgres?sslmode=disable","schema":"archive"})).unwrap();
    let options = connect_options(&db, "abcdefghijklmnopqrst").unwrap();
    assert!(matches!(
        options.get_ssl_mode(),
        sqlx::postgres::PgSslMode::VerifyFull
    ));
    assert!(connect_options(&db, "otherprojectxxxxxxxx").is_err());
    db.url = "postgres://user:secret@127.0.0.1/postgres".into();
    assert!(connect_options(&db, "abcdefghijklmnopqrst").is_err());
    db.backend = DatabaseBackend::Local;
    assert!(connect_options(&db, "").is_err());
    db.workspace_id = Some(Uuid::new_v4());
    assert!(connect_options(&db, "").is_ok());
    db.url = "postgres://user:secret@example.com/postgres".into();
    assert!(connect_options(&db, "").is_err());
}
#[test]
fn settings_changes_and_execution_are_mutually_exclusive() {
    let activity = researchops::settings::api::Activity::default();
    let run = activity.run().unwrap();
    assert!(activity.change().is_err());
    let parallel = activity.run().unwrap();
    drop(run);
    assert!(activity.change().is_err());
    drop(parallel);
    let change = activity.change().unwrap();
    assert!(activity.run().is_err());
    assert!(activity.change().is_err());
    drop(change);
    assert!(activity.run().is_ok());
}
#[cfg(windows)]
#[test]
fn windows_credential_manager_retains_the_same_key() {
    let scope = format!("fixture-{}", Uuid::new_v4());
    let location = KeyLocation::Windows(scope.clone());
    let dir = tempfile::tempdir().unwrap();
    let result = (|| -> anyhow::Result<()> {
        let first = location.initialize(&dir.path().join("absent-bootstrap"))?;
        let restored = KeyLocation::Windows(scope.clone()).read()?;
        assert_eq!(first.id(), restored.id());
        assert_eq!(
            location
                .initialize(&dir.path().join("absent-bootstrap"))?
                .id(),
            first.id()
        );
        Ok(())
    })();
    let _ = keyring::Entry::new("ResearchOps", &scope)
        .unwrap()
        .delete_credential();
    result.unwrap();
}
