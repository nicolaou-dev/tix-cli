use crate::{
    git,
    restore::RestoreGuard,
    ticket::{Priority, Status, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum AddError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error("command failed: {0}")]
    CommandFailed(String),
}

pub fn add(
    title: String,
    body: String,
    status: Status,
    priority: Priority,
) -> Result<String, AddError> {
    let _guard = RestoreGuard;

    let ticket = Ticket::new(title, status, priority, body)?;
    ticket.write()?;

    git::add(&format!("{} New: {}", ticket.id, ticket.title))
        .map_err(|e| AddError::CommandFailed(e.to_string()))?;

    Ok(ticket.id)
}

#[cfg(test)]
mod tests {
    use crate::{
        add::{AddError, add},
        git,
        ticket::{self, TicketError},
    };
    use sealed_test::prelude::*;

    #[sealed_test]
    fn add_creates_ticket_and_commits() {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        git::run_git(&["init", "-q"]).expect("Failed to initialize git repo");
        let id = add(
            "Test Title".to_string(),
            "Test Body".to_string(),
            ticket::Status::Todo,
            ticket::Priority::A,
        )
        .expect("Failed to add ticket");

        let dir = std::path::Path::new(".tix").join(&id);

        assert_eq!(
            std::fs::read_to_string(dir.join("title.md")).expect("title.md should be readable"),
            "Test Title"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("body.md")).expect("body.md should be readable"),
            "Test Body"
        );
        assert!(dir.join("s=t").exists(), "s=t should exist");
        assert!(dir.join("p=a").exists(), "p=a should exist");

        // Assert the commit subject is exactly "<id> New: <title>"
        let log = git::run_git(&["log", "-1", "--format=%s"]).expect("git log should run");
        assert_eq!(log.trim(), format!("{id} New: Test Title"));
    }

    #[sealed_test]
    fn add_with_empty_title_fails() {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        git::run_git(&["init", "-q"]).expect("Failed to initialize git repo");
        let err = add(
            "".to_string(),
            "Test Body".to_string(),
            ticket::Status::Todo,
            ticket::Priority::A,
        )
        .unwrap_err();

        assert!(matches!(err, AddError::Ticket(TicketError::EmptyTitle)));
    }
}
