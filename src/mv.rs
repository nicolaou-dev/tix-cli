use crate::{
    oplog::{self, Change, OplogError},
    ticket::{Status, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum MvError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error("invalid ticket id")]
    InvalidTicketId,
    #[error(transparent)]
    OpLog(#[from] OplogError),
}

pub fn mv(ticket_id: &str, status: Status) -> Result<String, MvError> {
    if ulid::Ulid::from_string(ticket_id).is_err() {
        return Err(MvError::InvalidTicketId);
    }

    Ticket::write_status(ticket_id, &status)?;

    let changes = vec![Change::Set {
        field: "s".into(),
        val: status.code().to_string(),
    }];
    oplog::commit(ticket_id, &changes)?;

    Ok(ticket_id.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{
        add::add,
        mv::{MvError, mv},
        test_util::{assert_chain, init_workspace, log_ops},
        ticket::{Priority, Status},
    };
    use sealed_test::prelude::*;

    #[sealed_test]
    fn mv_appends_status_set() {
        init_workspace();
        let id = add(
            "Test Task".to_string(),
            "This is a test task.".to_string(),
            Status::Backlog,
            Priority::Z,
        )
        .expect("Failed to add ticket");

        mv(&id, Status::Doing).expect("Failed to move ticket");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 6, "5 from add + 1 status set");
        assert_eq!(ops[5]["op"], "set");
        assert_eq!(ops[5]["field"], "s");
        assert_eq!(ops[5]["val"], "w");
        assert_chain(&ops);
    }

    #[sealed_test]
    fn mv_invalid_id_fails() {
        init_workspace();
        let err = mv("not-a-ulid", Status::Doing).unwrap_err();
        assert!(matches!(err, MvError::InvalidTicketId));
    }
}
