use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config key not found: {0}")]
    NotFound(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub fn config_get(key: &str) -> Result<String, ConfigError> {
    let path = Path::new(".tix").join(".config").join(key);

    match std::fs::read_to_string(path) {
        Ok(value) => Ok(value),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(ConfigError::NotFound(key.to_string()))
        }
        Err(e) => Err(e.into()),
    }
}

pub fn config_set(key: &str, value: &str) -> Result<(), ConfigError> {
    let path = Path::new(".tix").join(".config").join(key);
    std::fs::write(path, value)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use sealed_test::prelude::*;

    use crate::config::{ConfigError, config_get, config_set};

    fn config_dir() {
        std::fs::create_dir_all(Path::new(".tix").join(".config")).expect("create .tix/.config");
    }

    #[sealed_test]
    fn set_and_get() {
        config_dir();

        config_set("user.name", "Test User").expect("Failed to set user.name");

        let user_get = config_get("user.name").expect("Failed to get user.name");
        assert_eq!(user_get, "Test User");
    }

    #[sealed_test]
    fn get_not_found_errors() {
        config_dir();

        let err = config_get("not.found").unwrap_err();
        assert!(matches!(err, ConfigError::NotFound(key) if key == "not.found"));
    }
}
