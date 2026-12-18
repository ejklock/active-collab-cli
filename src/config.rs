#![allow(dead_code)]

use std::path::PathBuf;

pub struct Config {
    pub db_path: PathBuf,
    pub task_cache_ttl_hours: u32,
}

pub fn load() -> Config {
    load_with(std::env::var("ACTIVE_COLLAB_DB").ok())
}

/// Build the config from an `ACTIVE_COLLAB_DB` value already read from the environment.
///
/// * `db_override` - the variable's value; `None` falls back to the home config dir.
fn load_with(db_override: Option<String>) -> Config {
    Config {
        db_path: resolve_db_path(db_override),
        task_cache_ttl_hours: 24,
    }
}

fn resolve_db_path(db_override: Option<String>) -> PathBuf {
    if let Some(val) = db_override {
        return PathBuf::from(val);
    }
    dirs::home_dir()
        .expect("cannot determine home directory")
        .join(".config")
        .join("active-collab")
        .join("active-collab.db")
}

#[cfg(test)]
#[path = "../tests/unit/config.rs"]
mod tests;
