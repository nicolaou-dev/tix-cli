use clap::{Args, Parser, Subcommand};
use std::time::Instant;

use crate::{
    add::add,
    amend::amend,
    config::{ConfigError, config_get, config_set},
    mv::mv,
};

mod add;
mod alias;
mod amend;
mod config;
mod editor;
mod ffi;
mod init;
mod mv;
mod oplog;
mod rm;
#[cfg(test)]
mod test_util;
mod ticket;

#[derive(Parser)]
#[command(name = "tix")]
#[command(about = "Tix filesystem-based ticket management system", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    ///
    #[command(external_subcommand)]
    External(Vec<String>),

    /// Initialize a new tix workspace
    Init(InitArgs),

    /// Get or set configuration values
    Config(ConfigArgs),

    /// Add a new ticket
    Add(AddArgs),

    /// Update ticket status
    Mv(MvArgs),

    /// Remove one or more tickets
    Rm(RmArgs),

    /// Amend a ticket (modify title, body, priority)
    Amend(AmendArgs),

    /// Undo the last change
    Undo,

    /// Redo the last undone change
    Redo,
}

#[derive(Args)]
struct AmendArgs {
    /// Ticket ID
    ticket_id: String,

    /// New ticket title
    #[arg(short, long)]
    title: Option<String>,

    /// New ticket body
    #[arg(short, long)]
    body: Option<String>,

    /// New ticket priority
    #[arg(short, long)]
    priority: Option<ticket::Priority>,
}

#[derive(Args)]
struct InitArgs {
    /// Author name (user.name)
    name: String,

    /// Author email (user.email)
    email: String,
}

#[derive(Args)]
struct ConfigArgs {
    /// Configuration key (e.g., user.name)
    key: String,

    /// Configuration value (if setting)
    value: Option<String>,
}

#[derive(Args)]
struct AddArgs {
    /// Ticket title
    #[arg(short, long)]
    title: Option<String>,

    /// Ticket body
    #[arg(short, long)]
    body: Option<String>,

    /// Ticket priority
    #[arg(short, long, default_value = "z")]
    priority: ticket::Priority,

    /// Ticket status
    #[arg(short, long, default_value = "todo")]
    status: ticket::Status,
}

#[derive(Args)]
struct MvArgs {
    /// Ticket ID
    ticket_id: String,

    /// New status
    status: ticket::Status,
}

#[derive(Args)]
struct RmArgs {
    /// Ticket ID(s) to remove
    #[arg(required = true)]
    ticket_ids: Vec<String>,
}

fn main() {
    let cli = Cli::parse();

    let start = Instant::now();
    let result = match cli.command {
        Commands::Init(args) => handle_init(args),
        Commands::Config(args) => handle_config(args),
        Commands::Add(args) => handle_add(args),
        Commands::Mv(args) => handle_mv(args),
        Commands::Rm(args) => handle_rm(args),
        Commands::Amend(args) => handle_amend(args),
        Commands::Undo => handle_undo(),
        Commands::Redo => handle_redo(),
        Commands::External(args) => handle_alias(args),
    };
    let duration = start.elapsed();

    match result {
        Ok(_) => {
            eprintln!("Command completed in {:.2?}", duration);
        }
        Err(err) => {
            eprintln!("Command failed in {:.2?}: {err}", duration);
            std::process::exit(1);
        }
    }
}

fn handle_init(args: InitArgs) -> anyhow::Result<()> {
    match init::init(args.name, args.email)? {
        init::InitOutcome::Initialized => println!("Initialized tix workspace"),
        init::InitOutcome::Reinitialized => println!("Reinitialized tix workspace"),
    }

    Ok(())
}

fn handle_config(args: ConfigArgs) -> anyhow::Result<()> {
    if let Some(value) = args.value {
        config_set(&args.key, &value)?;
    } else {
        match config_get(&args.key) {
            Ok(value) => println!("{value}"),
            // An unset key prints nothing, mirroring the previous `None` case.
            Err(ConfigError::NotFound(_)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

fn handle_add(args: AddArgs) -> anyhow::Result<()> {
    let (title, body, priority, status) = if let Some(title) = args.title {
        // Use provided arguments
        (title, args.body, args.priority, args.status)
    } else {
        // Open editor for interactive input
        editor::open_editor_for_ticket()?
    };

    let body = body.unwrap_or_default();
    let result = add(title, body, status, priority)?;
    println!("{result}");
    Ok(())
}

fn handle_mv(args: MvArgs) -> anyhow::Result<()> {
    let status = args.status;
    mv(&args.ticket_id, status.clone())?;
    println!("Ticket {} status updated to {status:?}", args.ticket_id);
    Ok(())
}

fn handle_rm(args: RmArgs) -> anyhow::Result<()> {
    for ticket_id in &args.ticket_ids {
        rm::rm(ticket_id)?;
    }
    Ok(())
}

fn handle_amend(args: AmendArgs) -> anyhow::Result<()> {
    // Interactive amend (open editor) is disabled pending its native port; see
    // the "Port interactive `tix amend` editor (with status)" ticket. Until then
    // amend requires at least one flag.
    if args.title.is_none() && args.body.is_none() && args.priority.is_none() {
        anyhow::bail!("Interactive amend is temporarily unavailable; pass -t/-b/-p flags");
    }

    let result = amend(
        &args.ticket_id,
        args.title.as_deref(),
        args.body.as_deref(),
        args.priority,
    )?;
    println!("{result}");
    Ok(())
}

fn handle_undo() -> anyhow::Result<()> {
    let result = ffi::undo()?;
    println!("{result}");
    Ok(())
}

fn handle_redo() -> anyhow::Result<()> {
    let result = ffi::redo()?;
    println!("{result}");
    Ok(())
}

fn handle_alias(args: Vec<String>) -> anyhow::Result<()> {
    Ok(alias::run_alias(&args)?)
}
