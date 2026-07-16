use std::process::Command;

use crate::git::{GitError, run_git};

#[derive(Debug, thiserror::Error)]
pub enum AliasError {
    #[error("no such alias: {0}")]
    NotFound(String),
    #[error("alias {0} is not a shell alias")]
    NotShell(String),
    #[error(transparent)]
    Git(#[from] GitError),
    #[error("failed to run alias: {0}")]
    Exec(#[from] std::io::Error),
}

pub fn run_alias(args: &[String]) -> Result<(), AliasError> {
    let name = &args[0];
    let key = format!("tix.alias.{name}");

    let value = match run_git(&["config", &key]) {
        Ok(value) => value,
        // git config exits 1 with empty stderr when the key is simply absent.
        Err(e) if e.code == Some(1) && e.stderr.is_empty() => {
            return Err(AliasError::NotFound(name.clone()));
        }
        // A malformed .tix config (exit 128) or any other failure is real.
        Err(e) => return Err(AliasError::Git(e)),
    };

    let body = value
        .trim_end()
        .strip_prefix('!')
        .ok_or_else(|| AliasError::NotShell(name.clone()))?;

    // In `sh -c <body> <arg0> <args...>` the arg after the body becomes $0,
    // then the user's extra args fill $1, $2, ... ($@).
    let status = Command::new("sh")
        .arg("-c")
        .arg(body)
        .arg("tix")
        .args(&args[1..])
        .status()?;

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use sealed_test::prelude::*;

    use crate::{
        alias::{AliasError, run_alias},
        git::run_git,
    };

    fn init_repo() {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        run_git(&["init", "-q"]).expect("Failed to initialize git repo");
    }

    #[sealed_test]
    fn runs_shell_body_and_passes_args() {
        init_repo();
        // Writes $1 to a file so we can assert the user's first arg lands in $1
        // (i.e. the throwaway $0 filler shifted args correctly).
        run_git(&["config", "tix.alias.greet", r#"!echo "$1" > out.txt"#])
            .expect("Failed to set alias");

        run_alias(&["greet".to_string(), "there".to_string()]).expect("alias should run");

        let out = std::fs::read_to_string("out.txt").expect("out.txt should be written");
        assert_eq!(out, "there\n");
    }

    #[sealed_test]
    fn missing_alias_is_not_found() {
        init_repo();

        let err = run_alias(&["bogus".to_string()]).unwrap_err();

        assert!(matches!(err, AliasError::NotFound(name) if name == "bogus"));
    }

    #[sealed_test]
    fn non_shell_alias_is_not_shell() {
        init_repo();
        run_git(&["config", "tix.alias.new", "add -s todo"]).expect("Failed to set alias");

        let err = run_alias(&["new".to_string()]).unwrap_err();

        assert!(matches!(err, AliasError::NotShell(name) if name == "new"));
    }
}
