use crate::{
    oplog::{self, Change, OplogError},
    ticket::{Priority, Ticket, TicketError},
};

#[derive(Debug, thiserror::Error)]
pub enum AmendError {
    #[error(transparent)]
    Ticket(#[from] TicketError),
    #[error(transparent)]
    OpLog(#[from] OplogError),
}

pub fn amend(
    id: &str,
    title: Option<&str>,
    body: Option<&str>,
    priority: Option<Priority>,
) -> Result<String, AmendError> {
    let mut changes = vec![];

    if let Some(t) = title {
        Ticket::write_title(id, t)?;
        changes.push(Change::Set {
            field: "title".into(),
            val: t.to_string(),
        });
    }

    if let Some(b) = body {
        Ticket::write_body(id, b)?;
        changes.push(Change::Set {
            field: "body".into(),
            val: b.to_string(),
        });
    }

    if let Some(p) = priority {
        Ticket::write_priority(id, &p)?;
        changes.push(Change::Set {
            field: "p".into(),
            val: p.code().to_string(),
        });
    }

    oplog::commit(id, &changes)?;

    Ok(id.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{
        add::add,
        amend::amend,
        test_util::{assert_chain, init_workspace, log_ops},
        ticket::{Priority, Status},
    };
    use sealed_test::prelude::*;

    /// A fresh ticket: title "Original Title", body "Original body", s=t, p=z.
    /// Its log holds 5 ops (create + 4 field sets) before any amend.
    fn setup_ticket() -> String {
        init_workspace();
        add(
            "Original Title".to_string(),
            "Original body".to_string(),
            Status::Todo,
            Priority::Z,
        )
        .expect("Failed to add ticket")
    }

    #[sealed_test]
    fn amend_title_appends_one_set() {
        let id = setup_ticket();

        amend(&id, Some("New Title"), None, None).expect("Failed to amend ticket");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 6, "5 from add + 1 title set");
        assert_eq!(ops[5]["op"], "set");
        assert_eq!(ops[5]["field"], "title");
        assert_eq!(ops[5]["val"], "New Title");
        assert_chain(&ops);
    }

    #[sealed_test]
    fn amend_body_appends_one_set() {
        let id = setup_ticket();

        amend(&id, None, Some("New body"), None).expect("Failed to amend ticket");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 6, "5 from add + 1 body set");
        assert_eq!(ops[5]["field"], "body");
        assert_eq!(ops[5]["val"], "New body");
        assert_chain(&ops);
    }

    #[sealed_test]
    fn amend_priority_appends_one_set() {
        let id = setup_ticket();

        amend(&id, None, None, Some(Priority::A)).expect("Failed to amend ticket");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 6, "5 from add + 1 priority set");
        assert_eq!(ops[5]["field"], "p");
        assert_eq!(ops[5]["val"], "a");
        assert_chain(&ops);
    }

    #[sealed_test]
    fn amend_multiple_fields_appends_one_op_each() {
        let id = setup_ticket();

        amend(&id, Some("New Title"), Some("New body"), Some(Priority::A))
            .expect("Failed to amend ticket");

        let ops = log_ops(&id);
        assert_eq!(ops.len(), 8, "5 from add + 3 field sets");
        assert_eq!(ops[5]["field"], "title");
        assert_eq!(ops[5]["val"], "New Title");
        assert_eq!(ops[6]["field"], "body");
        assert_eq!(ops[6]["val"], "New body");
        assert_eq!(ops[7]["field"], "p");
        assert_eq!(ops[7]["val"], "a");
        assert_chain(&ops);
    }
}
