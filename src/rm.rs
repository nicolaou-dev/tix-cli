use std::path::Path;

use thiserror::Error;

use crate::oplog::{self, Change, OplogError};

#[derive(Debug, Error)]
pub enum RmError {
    #[error("Ticket Not Found")]
    TicketNotFound,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    OpLog(#[from] OplogError),
}

pub fn rm(ticket_id: &str) -> Result<(), RmError> {
    let path = Path::new(".tix").join(ticket_id);

    if !path.try_exists()? {
        return Err(RmError::TicketNotFound);
    }

    let changes = vec![Change::Delete];
    oplog::commit(ticket_id, &changes)?;

    // Delete only projection files. Leaving the log.jsonl as a tombstone file
    for entry in std::fs::read_dir(&path)? {
        let entry = entry?;
        if entry.file_name() != "log.jsonl" {
            std::fs::remove_file(entry.path())?; // projection files only
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        add::add,
        rm::{RmError, rm},
        test_util::{assert_chain, init_workspace, log_ops},
        ticket::{Priority, Status},
    };
    use sealed_test::prelude::*;

    #[sealed_test]
    fn rm_appends_tombstone_and_keeps_log() {
        init_workspace();
        let id = add(
            "Doomed".to_string(),
            "bye".to_string(),
            Status::Todo,
            Priority::A,
        )
        .expect("Failed to add ticket");

        let dir = std::path::Path::new(".tix").join(&id);

        rm(&id).expect("Failed to remove ticket");

        // Projection is gone, but the log survives as a tombstone.
        assert!(!dir.join("title.md").exists(), "projection should be removed");
        assert!(dir.join("log.jsonl").exists(), "log should be kept");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 6, "5 from add + delete tombstone");
        assert_eq!(ops[5]["op"], "delete");
        assert_chain(&ops);
    }

    #[sealed_test]
    fn rm_nonexistent_returns_not_found() {
        init_workspace();

        let err = rm("01ZZZZZZZZZZZZZZZZZZZZZZZZ").unwrap_err();
        assert!(matches!(err, RmError::TicketNotFound));
        assert!(
            !std::path::Path::new(".tix/01ZZZZZZZZZZZZZZZZZZZZZZZZ").exists(),
            "no phantom dir should be created",
        );
    }
}
