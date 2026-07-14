use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum TicketError {
    #[error("title cannot be empty")]
    EmptyTitle,
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone, clap::ValueEnum, strum::Display, strum::EnumString)]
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

#[derive(Clone, clap::ValueEnum, strum::Display, strum::EnumString)]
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

    pub fn write(&self) -> Result<(), TicketError> {
        let dir = Path::new(".tix").join(&self.id);
        std::fs::create_dir(&dir)?;

        std::fs::write(dir.join("title.md"), &self.title)?;
        std::fs::write(dir.join("body.md"), &self.body)?;
        std::fs::write(dir.join(self.status.to_string()), "")?;
        std::fs::write(dir.join(self.priority.to_string()), "")?;
        Ok(())
    }
}
