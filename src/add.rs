use crate::{
    oplog::{self, Change, OplogError},
    ticket::{Priority, Status, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum AddError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error(transparent)]
    OpLog(#[from] OplogError),
}

pub fn add(
    title: String,
    body: String,
    status: Status,
    priority: Priority,
) -> Result<String, AddError> {
    let ticket = Ticket::new(
        title.clone(),
        status.clone(),
        priority.clone(),
        body.clone(),
    )?;
    ticket.write()?;

    let changes = vec![
        Change::Create,
        Change::Set {
            field: "title".into(),
            val: title,
        },
        Change::Set {
            field: "body".into(),
            val: body,
        },
        Change::Set {
            field: "s".into(),
            val: status.code().to_string(),
        },
        Change::Set {
            field: "p".into(),
            val: priority.code().to_string(),
        },
    ];

    oplog::commit(&ticket.id, &changes)?;

    Ok(ticket.id)
}

#[cfg(test)]
mod tests {
    use crate::{
        add::{AddError, add},
        test_util::{assert_chain, init_workspace, log_ops},
        ticket::{self, TicketError},
    };
    use sealed_test::prelude::*;

    #[sealed_test]
    fn add_appends_create_then_field_sets() {
        init_workspace();
        let id = add(
            "Test Title".to_string(),
            "Test Body".to_string(),
            ticket::Status::Todo,
            ticket::Priority::A,
        )
        .expect("Failed to add ticket");

        let ops = log_ops(&id);

        assert_eq!(ops.len(), 5, "create + 4 field sets");
        assert_eq!(ops[0]["op"], "create");
        assert_eq!(ops[0]["ticket"], id.as_str());
        assert_eq!(ops[0]["actor"], "tester@example.com");

        assert_eq!(ops[1]["op"], "set");
        assert_eq!(ops[1]["field"], "title");
        assert_eq!(ops[1]["val"], "Test Title");

        assert_eq!(ops[2]["field"], "body");
        assert_eq!(ops[2]["val"], "Test Body");

        assert_eq!(ops[3]["field"], "s");
        assert_eq!(ops[3]["val"], "t");

        assert_eq!(ops[4]["field"], "p");
        assert_eq!(ops[4]["val"], "a");

        assert_chain(&ops);
    }

    #[sealed_test]
    fn add_with_empty_title_fails() {
        init_workspace();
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
