mod client;
mod contract;
mod display;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use client::TachyonClient;
use contract::{PreviewEngine, Registration};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Tachyon API base URL
    #[arg(long, global = true, env = "TACHYON_API_URL")]
    api_url: Option<String>,
    /// Tachyon tenant to use
    #[arg(long, global = true, env = "TACHYON_TENANT_ID")]
    tenant_id: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Manage Linear Issue creation monitors in Tachyon
    Monitor {
        #[command(subcommand)]
        command: MonitorCommand,
    },
    /// Read the signed-in user's Tachyon inbox
    Inbox {
        #[command(subcommand)]
        command: InboxCommand,
    },
}

#[derive(Subcommand)]
enum MonitorCommand {
    /// Show published Bot versions, Linear connections and their teams
    Options,
    /// List monitors stored by Tachyon
    List {
        /// Cursor returned by the previous page
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Register a monitor using an explicitly selected preview and published Bot version
    Register {
        /// Published Bot ID from monitor options
        #[arg(long, value_parser = parse_id)]
        bot: String,
        /// Version of the selected published Bot
        #[arg(long, value_parser = parse_id)]
        bot_version: String,
        /// Linear connection ID from monitor options
        #[arg(long, value_parser = parse_id)]
        connection: String,
        /// Linear team ID for the selected connection
        #[arg(long, value_parser = parse_id)]
        team: String,
        /// Execution engine to opt in to for this monitor
        #[arg(long, value_enum)]
        engine: PreviewEngine,
    },
    /// Stop a monitor by its Tachyon ID
    Stop {
        #[arg(value_parser = parse_id)]
        id: String,
    },
}

#[derive(Subcommand)]
enum InboxCommand {
    /// List review statuses from Tachyon
    List {
        /// Cursor returned by the previous page
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Fetch the current review details and permitted Linear link
    Show {
        #[arg(value_parser = parse_id)]
        id: String,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let api_url = cli.api_url.context("set --api-url or TACHYON_API_URL")?;
    let tenant_id = cli
        .tenant_id
        .context("set --tenant-id or TACHYON_TENANT_ID")?;
    let token = std::env::var("TACHYON_AUTH_TOKEN").context("set TACHYON_AUTH_TOKEN")?;
    let client = TachyonClient::new(&api_url, &tenant_id, &token)?;

    match cli.command {
        Command::Monitor { command } => match command {
            MonitorCommand::Options => display::options(client.options().await?),
            MonitorCommand::List { cursor } => {
                let page = client.monitors(cursor.as_deref()).await?;
                display::page(page, "No monitors.", display::monitor);
            }
            MonitorCommand::Register {
                bot,
                bot_version,
                connection,
                team,
                engine,
            } => {
                let monitor = client
                    .register(&Registration {
                        bot_id: bot,
                        bot_version,
                        connection_id: connection,
                        team_id: team,
                        engine,
                    })
                    .await?;
                display::monitor(monitor);
            }
            MonitorCommand::Stop { id } => display::monitor(client.stop(&id).await?),
        },
        Command::Inbox { command } => match command {
            InboxCommand::List { cursor } => {
                let page = client.inbox(cursor.as_deref()).await?;
                display::page(page, "No inbox items.", display::inbox_summary);
            }
            InboxCommand::Show { id } => display::inbox_item(client.inbox_item(&id).await?),
        },
    }
    Ok(())
}

fn parse_id(value: &str) -> Result<String, &'static str> {
    if value.is_empty()
        || matches!(value, "." | "..")
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '/' | '\\'))
    {
        return Err("expected a non-empty ID without spaces or path separators");
    }
    Ok(value.to_owned())
}
