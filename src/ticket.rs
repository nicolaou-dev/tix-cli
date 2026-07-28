use std::path::Path;
use strum::IntoEnumIterator;

#[derive(Debug, thiserror::Error)]
pub enum TicketError {
    #[error("title cannot be empty")]
    EmptyTitle,
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, Debug, clap::ValueEnum, strum::Display, strum::EnumString, strum::EnumIter)]
pub enum Status {
    #[strum(serialize = "s=b")]
    Backlog,
    #[strum(serialize = "s=t")]
    Todo,
    #[strum(serialize = "s=w")]
    Doing,
    #[strum(serialize = "s=d")]
    Done,
}

#[derive(Clone, clap::ValueEnum, strum::Display, strum::EnumString, strum::EnumIter)]
pub enum Priority {
    #[strum(serialize = "p=a")]
    A,
    #[strum(serialize = "p=b")]
    B,
    #[strum(serialize = "p=c")]
    C,
    #[strum(serialize = "p=z")]
    Z,
}

impl Status {
    /// The bare status code (the `X` in the `s=X` marker), stable for the op-log.
    pub fn code(&self) -> &'static str {
        match self {
            Status::Backlog => "b",
            Status::Todo => "t",
            Status::Doing => "w",
            Status::Done => "d",
        }
    }
}

impl Priority {
    /// The bare priority code (the `X` in the `p=X` marker), stable for the op-log.
    pub fn code(&self) -> &'static str {
        match self {
            Priority::A => "a",
            Priority::B => "b",
            Priority::C => "c",
            Priority::Z => "z",
        }
    }
}

pub struct Ticket {
    pub id: String,
    pub title: String,
    status: Status,
    priority: Priority,
    body: String,
}

impl Ticket {
    pub fn new(
        title: String,
        status: Status,
        priority: Priority,
        body: String,
    ) -> Result<Self, TicketError> {
        if title.trim().is_empty() {
            return Err(TicketError::EmptyTitle);
        }

        let id = ulid::Ulid::r#gen().to_string();
        Ok(Self {
            id,
            title,
            status,
            priority,
            body,
        })
    }

    pub fn write_title(id: &str, title: &str) -> Result<(), TicketError> {
        let path = Path::new(".tix").join(id).join("title.md");
        std::fs::write(path, title)?;
        Ok(())
    }

    pub fn write_body(id: &str, body: &str) -> Result<(), TicketError> {
        let path = Path::new(".tix").join(id).join("body.md");
        std::fs::write(path, body)?;
        Ok(())
    }

    pub fn write_status(id: &str, status: &Status) -> Result<(), TicketError> {
        let dir = Path::new(".tix").join(id);

        // Cleanup any existing status. Useful when updating status
        for s in Status::iter() {
            let _ = std::fs::remove_file(dir.join(s.to_string()));
        }

        let path = dir.join(status.to_string());
        std::fs::write(path, "")?;
        Ok(())
    }

    pub fn write_priority(id: &str, priority: &Priority) -> Result<(), TicketError> {
        let dir = Path::new(".tix").join(id);

        // Cleanup any existing priority. Useful when updating priority
        for p in Priority::iter() {
            let _ = std::fs::remove_file(dir.join(p.to_string()));
        }

        let path = dir.join(priority.to_string());
        std::fs::write(path, "")?;
        Ok(())
    }

    pub fn write(&self) -> Result<(), TicketError> {
        let dir = Path::new(".tix").join(&self.id);
        std::fs::create_dir(&dir)?;

        Self::write_title(&self.id, &self.title)?;
        Self::write_body(&self.id, &self.body)?;
        Self::write_status(&self.id, &self.status)?;
        Self::write_priority(&self.id, &self.priority)?;

        Ok(())
    }
}
