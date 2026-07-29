use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::config::{self, ConfigError};

#[derive(Debug, thiserror::Error)]
pub enum AliasError {
    #[error("alias {0} is not a shell alias")]
    NotShell(String),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("failed to run alias: {0}")]
    Exec(#[from] std::io::Error),
}

/// Resolves `<name>` to its shell alias and builds the `sh -c` command without
/// running it. Split out from `run_alias` so it stays testable: `run_alias`
/// `exec`s (replacing this process), which a unit test can't call directly.
fn build_alias_command(args: &[String]) -> Result<Command, AliasError> {
    let name = &args[0];

    // A missing key surfaces as `ConfigError::NotFound`, propagated as-is.
    let value = config::config_get(&format!("alias.{name}"))?;

    let body = value
        .trim_end()
        .strip_prefix('!')
        .ok_or_else(|| AliasError::NotShell(name.clone()))?;

    // In `sh -c <body> <arg0> <args...>` the arg after the body becomes $0,
    // then the user's extra args fill $1, $2, ... ($@).
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(body).arg("tix").args(&args[1..]);
    Ok(cmd)
}

pub fn run_alias(args: &[String]) -> Result<(), AliasError> {
    // Running the alias is tix's final act, so replace this process with the
    // shell via exec instead of fork + wait. exec only returns on failure; on
    // success the shell inherits our stdio and its exit code becomes tix's.
    let err = build_alias_command(args)?.exec();
    Err(AliasError::Exec(err))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use sealed_test::prelude::*;

    use crate::{
        alias::{AliasError, build_alias_command, run_alias},
        config::{ConfigError, config_set},
    };

    /// Seeds an alias as a plain file under `.tix/.config/`, matching how `init`
    /// and `config_set` store them (no git).
    fn seed_alias(name: &str, value: &str) {
        std::fs::create_dir_all(Path::new(".tix").join(".config")).expect("create .tix/.config");
        config_set(&format!("alias.{name}"), value).expect("Failed to seed alias");
    }

    #[sealed_test]
    fn runs_shell_body_and_passes_args() {
        // Writes $1 to a file so we can assert the user's first arg lands in $1
        // (i.e. the throwaway $0 filler shifted args correctly). We build the
        // command and run it as a child; run_alias itself exec()s and would
        // replace the test process.
        seed_alias("greet", r#"!echo "$1" > out.txt"#);

        let status = build_alias_command(&["greet".to_string(), "there".to_string()])
            .expect("alias should resolve")
            .status()
            .expect("alias should run");
        assert!(status.success());

        let out = std::fs::read_to_string("out.txt").expect("out.txt should be written");
        assert_eq!(out, "there\n");
    }

    #[sealed_test]
    fn alias_exit_code_propagates() {
        // The shell's exit code is what exec() hands back to the OS as tix's.
        seed_alias("boom", "!exit 3");

        let status = build_alias_command(&["boom".to_string()])
            .expect("alias should resolve")
            .status()
            .expect("alias should run");
        assert_eq!(status.code(), Some(3));
    }

    #[sealed_test]
    fn missing_alias_is_not_found() {
        // Nothing seeded: the alias file doesn't exist, so config_get reports it.
        let err = run_alias(&["bogus".to_string()]).unwrap_err();

        assert!(matches!(
            err,
            AliasError::Config(ConfigError::NotFound(key)) if key == "alias.bogus"
        ));
    }

    #[sealed_test]
    fn non_shell_alias_is_not_shell() {
        seed_alias("new", "add -s todo");

        let err = run_alias(&["new".to_string()]).unwrap_err();

        assert!(matches!(err, AliasError::NotShell(name) if name == "new"));
    }
}
