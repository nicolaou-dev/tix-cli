use std::process::Command;

pub fn run_git(args: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .args(["-C", ".tix"]) // run inside .tix
        .args(args)
        .output()?; // captures stdout/stderr instead of printing them

    if !output.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn restore() -> anyhow::Result<()> {
    run_git(&["reset", "--hard"])?; // drop tracked changes back to HEAD
    run_git(&["clean", "-fd"])?; // -f force, -d remove untracked dirs (your stray ticket dir)
    Ok(())
}

pub fn add(message: &str) -> anyhow::Result<()> {
    run_git(&["add", "-A"])?;
    run_git(&["commit", "-m", message])?;
    Ok(())
}
