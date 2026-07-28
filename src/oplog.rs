use std::io::Write;
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

use rev_lines::RevLines;
use serde::{Deserialize, Serialize};

use crate::config::{ConfigError, config_require};

pub enum Change {
    Create,
    Set { field: String, val: String },
    Delete,
}

#[derive(Debug, thiserror::Error)]
pub enum OplogError {
    #[error("serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    RevLines(#[from] rev_lines::RevLinesError),
}

#[derive(Serialize, Deserialize)]
struct OpID(String);
#[derive(Serialize, Deserialize)]
struct TicketID(String);
#[derive(Serialize, Deserialize, Clone)]
struct Actor(String);
#[derive(Deserialize)]
struct Tip {
    id: OpID,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OpKind {
    Create,
    Set,
    Delete,
}

#[derive(Serialize, Deserialize)]
struct OpContent {
    ticket: TicketID,
    parent: Vec<OpID>,
    op: OpKind,
    field: Option<String>,
    val: Option<String>,
    actor: Actor,
}

impl OpContent {
    fn id(&self) -> Result<OpID, OplogError> {
        let bytes = serde_json::to_vec(self)?;
        let hash = blake3::hash(&bytes);
        Ok(OpID(hash.to_hex().to_string()))
    }
}

#[derive(Serialize, Deserialize)]
struct Op {
    id: OpID,
    #[serde(flatten)]
    content: OpContent,
}

pub fn commit(ticket: &str, changes: &[Change]) -> Result<(), OplogError> {
    let path = Path::new(".tix").join(ticket).join("log.jsonl");

    let oplog = match File::open(&path) {
        Ok(f) => Some(f),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };

    let tip = match oplog {
        Some(f) => RevLines::new(f).next().transpose()?,
        None => None,
    };

    let mut parent = match tip {
        Some(tip) => vec![serde_json::from_str::<Tip>(&tip)?.id],
        None => vec![],
    };
    let user_email = config_require("user.email")?;
    let actor = Actor(user_email);

    let mut lines = String::new();

    for change in changes {
        let (op, field, val) = match change {
            Change::Create => (OpKind::Create, None, None),
            Change::Set { field, val } => (OpKind::Set, Some(field.clone()), Some(val.clone())),
            Change::Delete => (OpKind::Delete, None, None),
        };
        let content = OpContent {
            ticket: TicketID(ticket.into()),
            parent,
            op,
            field,
            val,
            actor: actor.clone(),
        };

        let id = content.id()?;
        let op = Op { id, content };
        lines.push_str(&serde_json::to_string(&op)?);
        lines.push('\n');

        parent = vec![op.id];
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(lines.as_bytes())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OpContent {
        OpContent {
            ticket: TicketID("01HZZZZZZZZZZZZZZZZZZZZZZZ".to_string()),
            parent: vec![],
            op: OpKind::Create,
            field: None,
            val: None,
            actor: Actor("tester@example.com".to_string()),
        }
    }

    #[test]
    fn id_is_deterministic_for_identical_content() {
        let a = sample().id().expect("hash");
        let b = sample().id().expect("hash");
        assert_eq!(a.0, b.0, "identical content must hash to the same id");
    }

    #[test]
    fn id_differs_when_content_differs() {
        let base = sample().id().unwrap();

        let mut other = sample();
        other.op = OpKind::Set;
        other.field = Some("title".to_string());
        other.val = Some("changed".to_string());
        let changed = other.id().unwrap();

        assert_ne!(base.0, changed.0, "different content must hash to a different id");
    }
}
