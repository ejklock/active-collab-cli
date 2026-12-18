use super::*;

#[test]
fn load_uses_the_db_override_when_set() {
    let cfg = load_with(Some("/tmp/test-override.db".to_owned()));
    assert_eq!(cfg.db_path, PathBuf::from("/tmp/test-override.db"));
}

#[test]
fn load_falls_back_to_home_config_dir() {
    let cfg = load_with(None);
    let home = dirs::home_dir().unwrap();
    let expected = home
        .join(".config")
        .join("active-collab")
        .join("active-collab.db");
    assert_eq!(cfg.db_path, expected);
}

#[test]
fn task_cache_ttl_hours_is_24() {
    let cfg = load_with(None);
    assert_eq!(cfg.task_cache_ttl_hours, 24);
}
