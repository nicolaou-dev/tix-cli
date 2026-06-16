// Native `rm` implementation. Unlike the other commands this does not go
// through the tix FFI library (which has no remove function); it manipulates
// the `.tix/` git repository directly, matching the library's conventions:
// cwd-relative `.tix/`, all git via `git -C .tix`, ULID-validated ticket ids,
// one atomic commit per operation, and a hard reset + clean rollback on error.

use std::path::Path;
use std::process::Command;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RmError {
    #[error("Not a tix repository")]
    NotARepository,
    #[error("Invalid ticket ID")]
    InvalidTicketId,
    #[error("Ticket Not Found")]
    TicketNotFound,
    #[error("File system error")]
    FileSystemError,
    #[error("Command failed")]
    CommandFailed,
}

/// Remove a ticket and commit the deletion. Returns the removed ticket's title.
pub fn rm(ticket_id: &str) -> Result<String, RmError> {
    if !is_valid_ulid(ticket_id) {
        return Err(RmError::InvalidTicketId);
    }

    if !Path::new(".tix").is_dir() {
        return Err(RmError::NotARepository);
    }

    let ticket_path = Path::new(".tix").join(ticket_id);
    if !ticket_path.is_dir() {
        return Err(RmError::TicketNotFound);
    }

    // Read the title before deleting it, for the commit message and output.
    let title = std::fs::read_to_string(ticket_path.join("title.md"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    // Roll back any partial filesystem/index changes if the operation fails,
    // mirroring the library's errdefer { resetHard; clean }.
    let result = remove_and_commit(ticket_id, &ticket_path, &title);
    if result.is_err() {
        let _ = git(&["reset", "--hard"]);
        let _ = git(&["clean", "-fd"]);
    }

    result.map(|()| title)
}

fn remove_and_commit(ticket_id: &str, ticket_path: &Path, title: &str) -> Result<(), RmError> {
    std::fs::remove_dir_all(ticket_path).map_err(|_| RmError::FileSystemError)?;

    git(&["add", "-A", "--", ticket_id])?;

    let message = format!("{ticket_id} Removed: {title}");
    git(&["commit", "-m", &message])?;

    Ok(())
}

/// Run `git -C .tix <args>`, mapping failures onto RmError.
fn git(args: &[&str]) -> Result<(), RmError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(".tix")
        .args(args)
        .output()
        .map_err(|_| RmError::CommandFailed)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("not a git repository") {
            return Err(RmError::NotARepository);
        }
        return Err(RmError::CommandFailed);
    }

    Ok(())
}

/// A ULID is 26 characters of Crockford base32 (excludes I, L, O, U).
fn is_valid_ulid(s: &str) -> bool {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    s.len() == 26
        && s.bytes()
            .all(|b| ALPHABET.contains(&b.to_ascii_uppercase()))
}
