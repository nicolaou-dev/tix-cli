use crate::git::run_git;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid config key: {0}")]
    InvalidKey(String),
    #[error("command failed: {0}")]
    CommandFailed(String),
    #[error("missing required config: {0}")]
    Missing(String),
}

pub fn config_get(key: &str) -> Result<Option<String>, ConfigError> {
    match run_git(&["config", key]) {
        Ok(value) => Ok(Some(value.trim_end().to_string())),
        Err(e) if e.code == Some(1) && e.stderr.is_empty() => Ok(None),
        Err(e) if e.code == Some(1) => Err(ConfigError::InvalidKey(key.to_string())),
        Err(e) => Err(ConfigError::CommandFailed(e.to_string())),
    }
}

pub fn config_require(key: &str) -> Result<String, ConfigError> {
    config_get(key)?.ok_or_else(|| ConfigError::Missing(key.to_string()))
}

pub fn config_set(key: &str, value: &str) -> Result<(), ConfigError> {
    match run_git(&["config", key, value]) {
        Ok(_) => Ok(()),
        Err(e) if matches!(e.code, Some(1) | Some(2)) => {
            Err(ConfigError::InvalidKey(key.to_string()))
        }
        Err(e) => Err(ConfigError::CommandFailed(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use sealed_test::prelude::*;

    use crate::{
        config::{ConfigError, config_get, config_set},
        git::run_git,
    };

    fn init_repo() {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        run_git(&["init", "-q"]).expect("Failed to initialize git repo");
    }

    #[sealed_test]
    fn set_and_get() {
        init_repo();

        config_set("user.name", "Test User").expect("Failed to set user.name");

        let user_get = config_get("user.name").expect("Failed to get user.name");
        assert_eq!(user_get, Some("Test User".to_string()));
    }

    #[sealed_test]
    fn get_not_found_returns_none() {
        init_repo();

        let not_found = config_get("not.found").expect("Failed to get not.found");
        assert_eq!(not_found, None);
    }

    #[sealed_test]
    fn get_invalid_key_errors() {
        init_repo();

        let invalid = config_get("invalid@key");
        assert!(matches!(invalid, Err(ConfigError::InvalidKey(_))));
    }

    #[sealed_test]
    fn set_invalid_key_errors() {
        init_repo();

        let invalid = config_set("invalid@key", "value");
        assert!(matches!(invalid, Err(ConfigError::InvalidKey(_))));
    }
}
