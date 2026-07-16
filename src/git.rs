use std::process::Command;

#[derive(Debug, thiserror::Error)]
#[error("git {args} failed (exit {code:?}): {stderr}")]
pub struct GitError {
    pub args: String,
    pub code: Option<i32>,
    pub stderr: String,
}

pub fn run_git(args: &[&str]) -> Result<String, GitError> {
    let output = Command::new("git")
        .args(["-C", ".tix"]) // run inside .tix
        .args(args)
        .output()
        .map_err(|e| GitError {
            args: args.join(" "),
            code: None,
            stderr: e.to_string(),
        })?;

    if !output.status.success() {
        return Err(GitError {
            args: args.join(" "),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn restore() -> anyhow::Result<()> {
    run_git(&["reset", "--hard"])?; // drop tracked changes back to HEAD
    run_git(&["clean", "-fd"])?; // -f force, -d remove untracked dirs (your stray ticket dir)
    Ok(())
}

pub fn add(message: &str) -> Result<(), GitError> {
    run_git(&["add", "-A"])?;
    run_git(&["commit", "-m", message])?;
    Ok(())
}
