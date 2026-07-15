use crate::{
    git,
    restore::RestoreGuard,
    ticket::{Priority, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum AmendError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error("command failed: {0}")]
    CommandFailed(String),
}

pub fn amend(
    id: &str,
    title: Option<&str>,
    body: Option<&str>,
    priority: Option<Priority>,
) -> Result<String, AmendError> {
    let _guard = RestoreGuard;

    let mut commits = vec![format!("{id} Amended\n")];

    if let Some(t) = title {
        Ticket::write_title(id, t)?;
        commits.push("title: updated\n".into());
    }

    if let Some(b) = body {
        Ticket::write_body(id, b)?;
        commits.push("body: updated\n".into());
    }

    if let Some(p) = priority {
        Ticket::write_priority(id, &p)?;
        commits.push("priority: updated\n".into());
    }

    let commit_message = commits.join("");
    git::add(&commit_message).map_err(|e| AmendError::CommandFailed(e.to_string()))?;

    Ok(id.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{
        add::add,
        amend::amend,
        git,
        ticket::{Priority, Status},
    };
    use sealed_test::prelude::*;

    /// Create an initialized repo with a single ticket to amend.
    /// Ticket starts as: title "Original Title", body "Original body",
    /// status Todo (s=t), priority Z (p=z).
    fn setup_ticket() -> String {
        std::fs::create_dir(".tix").expect("Failed to create .tix dir");
        git::run_git(&["init", "-q"]).expect("Failed to initialize git repo");
        add(
            "Original Title".to_string(),
            "Original body".to_string(),
            Status::Todo,
            Priority::Z,
        )
        .expect("Failed to add ticket")
    }

    /// Raw message (`%B`) of the most recent commit.
    fn last_commit_message() -> String {
        git::run_git(&["log", "-1", "--format=%B"]).expect("git log should run")
    }

    #[sealed_test]
    fn amend_updates_title_only() {
        let id = setup_ticket();

        amend(&id, Some("New Title"), None, None).expect("Failed to amend ticket");

        let dir = std::path::Path::new(".tix").join(&id);
        assert_eq!(
            std::fs::read_to_string(dir.join("title.md")).expect("title.md should be readable"),
            "New Title"
        );

        let log = last_commit_message();
        assert!(
            log.contains(&format!("{id} Amended")),
            "subject should be '<id> Amended', got: {log}"
        );
        assert!(log.contains("title: updated"), "should note title update");
    }

    #[sealed_test]
    fn amend_updates_body_only() {
        let id = setup_ticket();

        amend(&id, None, Some("New body"), None).expect("Failed to amend ticket");

        let dir = std::path::Path::new(".tix").join(&id);
        assert_eq!(
            std::fs::read_to_string(dir.join("body.md")).expect("body.md should be readable"),
            "New body"
        );

        let log = last_commit_message();
        assert!(
            log.contains(&format!("{id} Amended")),
            "subject should be '<id> Amended', got: {log}"
        );
        assert!(log.contains("body: updated"), "should note body update");
    }

    #[sealed_test]
    fn amend_updates_priority_and_removes_old_marker() {
        let id = setup_ticket();

        amend(&id, None, None, Some(Priority::A)).expect("Failed to amend ticket");

        let dir = std::path::Path::new(".tix").join(&id);
        assert!(dir.join("p=a").exists(), "new p=a should exist");
        assert!(!dir.join("p=z").exists(), "old p=z should be removed");

        let log = last_commit_message();
        assert!(
            log.contains(&format!("{id} Amended")),
            "subject should be '<id> Amended', got: {log}"
        );
        assert!(log.contains("priority: updated"), "should note priority update");
    }

    #[sealed_test]
    fn amend_multiple_fields_commits_expected_message() {
        let id = setup_ticket();

        amend(&id, Some("New Title"), Some("New body"), Some(Priority::A))
            .expect("Failed to amend ticket");

        let dir = std::path::Path::new(".tix").join(&id);
        assert_eq!(
            std::fs::read_to_string(dir.join("title.md")).expect("title.md should be readable"),
            "New Title"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("body.md")).expect("body.md should be readable"),
            "New body"
        );
        assert!(dir.join("p=a").exists(), "p=a should exist");
        assert!(!dir.join("p=z").exists(), "old p=z should be removed");

        // Commit records the amend and which fields changed.
        let log = last_commit_message();
        assert!(
            log.contains(&format!("{id} Amended")),
            "subject should be '<id> Amended', got: {log}"
        );
        assert!(log.contains("title: updated"), "should note title update");
        assert!(log.contains("body: updated"), "should note body update");
        assert!(log.contains("priority: updated"), "should note priority update");
    }
}
