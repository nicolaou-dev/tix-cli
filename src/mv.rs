use std::path::Path;
use strum::IntoEnumIterator;

use crate::{
    git,
    restore::RestoreGuard,
    ticket::{Status, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum MvError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error("invalid ticket id")]
    InvalidTicketId,
    #[error("no status marker found for {0}")]
    NoStatus(String),
    #[error("command failed: {0}")]
    CommandFailed(String),
}

pub fn mv(ticket_id: &str, status: Status) -> Result<String, MvError> {
    let _guard = RestoreGuard;

    if ulid::Ulid::from_string(ticket_id).is_err() {
        return Err(MvError::InvalidTicketId);
    }

    let current = current_status(ticket_id)?;

    Ticket::write_status(ticket_id, &status)?;

    let message = format!("{ticket_id}: status {current:?} -> {status:?}");
    git::add(&message).map_err(|e| MvError::CommandFailed(e.to_string()))?;

    Ok(ticket_id.to_string())
}

fn current_status(ticket_id: &str) -> Result<Status, MvError> {
    let dir = Path::new(".tix").join(ticket_id);
    Status::iter()
        .find(|s| dir.join(s.to_string()).exists())
        .ok_or_else(|| MvError::NoStatus(ticket_id.to_string()))
}

#[cfg(test)]
mod tests {
    use crate::{
        add::add,
        git,
        mv::mv,
        ticket::{Priority, Status},
    };
    use sealed_test::prelude::*;

    #[sealed_test]
    fn mv_updates_ticket_status() {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        git::run_git(&["init", "-q"]).expect("Failed to initialize git repo");

        let id = add(
            "Test Task".to_string(),
            "This is a test task.".to_string(),
            Status::Backlog,
            Priority::Z,
        )
        .expect("Failed to add ticket");

        let dir = std::path::Path::new(".tix").join(&id);
        assert!(
            dir.join("s=b").exists(),
            "s=b (backlog) should exist initially"
        );

        mv(&id, Status::Doing).expect("Failed to move ticket");

        assert!(!dir.join("s=b").exists(), "s=b should be removed after move");
        assert!(
            dir.join("s=w").exists(),
            "s=w (doing) should exist after move"
        );
    }
}
