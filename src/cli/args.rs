use clap::{Parser, Subcommand};
use yunpao::i18n::tr;

/// Program arguments
#[derive(Parser, Debug)]
#[command(name = "Yunpao")]
#[command(version)]
#[command(about = tr("help-program-about"))]
#[command(long_about = None)] // TODO: Write long about
pub struct Args {
    #[arg(help = tr("help-verbose"))]
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Subcommands
    #[command(subcommand)]
    pub command: Commands,
}

/// Subcommands
#[derive(Subcommand, Debug)]
pub enum Commands {
    #[command(about = tr("help-init"))]
    Init,
    #[command(about = tr("help-push"))]
    Push,
    #[command(about = tr("help-pull"))]
    Pull,
    #[command(about = tr("help-run"))]
    Run {
        #[arg(help = tr("help-action"))]
        action: String,
        #[arg(help = tr("help-watch-after"))]
        #[arg(short, long)]
        watch: bool,
        #[arg(help = tr("help-force"))]
        #[arg(short, long)]
        force: bool,
        #[arg(help = tr("help-no-sync"))]
        #[arg(long)]
        no_sync: bool,
        #[arg(help = tr("help-action-args"))]
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    #[command(about = tr("help-logs"))]
    Logs {
        #[arg(help = tr("help-monitor"))]
        action: String,
        #[arg(help = tr("help-watch-logs"))]
        #[arg(short, long)]
        watch: bool,
    },
    #[command(about = tr("help-watch"))]
    Watch {
        #[arg(help = tr("help-monitor"))]
        action: String,
    },
    #[command(about = tr("help-kill"))]
    Kill {
        #[arg(help = tr("help-kill-action"))]
        action: String,
    },
    #[command(about = tr("help-exec"))]
    Exec {
        #[arg(help = tr("help-exec-command"))]
        command: String,
        #[arg(help = tr("help-watch-after"))]
        #[arg(short, long)]
        watch: bool,
        #[arg(help = tr("help-force"))]
        #[arg(short, long)]
        force: bool,
        #[arg(help = tr("help-no-sync"))]
        #[arg(long)]
        no_sync: bool,
        #[arg(help = tr("help-exec-args"))]
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    #[command(about = tr("help-ask"))]
    Ask {
        #[arg(help = tr("help-request"))]
        request: String,
        #[arg(help = tr("help-run-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-tui"))]
    Tui,
    #[command(about = tr("help-ui"))]
    Ui {
        #[arg(help = tr("help-port"))]
        #[arg(short, long, default_value_t = 8080)]
        port: u16,
        #[arg(help = tr("help-no-open"))]
        #[arg(long)]
        no_open: bool,
    },
    #[command(about = tr("help-ssh"))]
    SSH,
    #[command(about = tr("help-clear"))]
    Clear {
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-edit"))]
    Edit {
        #[arg(help = tr("help-global"))]
        #[arg(short, long)]
        global: bool,
    },
    #[command(about = tr("help-server"))]
    Server {
        #[command(subcommand)]
        command: ServerCommands,
    },
    #[command(about = tr("help-session"))]
    Session {
        #[command(subcommand)]
        command: SessionCommands,
    },
    #[command(about = tr("help-archive"))]
    Archive {
        #[command(subcommand)]
        command: ArchiveCommand,
    },
    #[command(about = tr("help-memory"))]
    Memory {
        #[command(subcommand)]
        command: MemoryCommand,
    },
}

#[derive(Subcommand, Debug)]
pub enum ArchiveCommand {
    #[command(about = tr("help-archive-save"))]
    Save {
        topic: String,
        run: String,
        #[arg(long, default_value = "")]
        lesson: String,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    #[command(about = tr("help-archive-list"))]
    List {
        #[arg(long)]
        topic: Option<String>,
        #[arg(long, default_value = "")]
        query: String,
    },
    #[command(about = tr("help-archive-show"))]
    Show { topic: String, run: String },
    #[command(about = tr("help-archive-verify"))]
    Verify { topic: String, run: String },
    #[command(about = tr("help-archive-guide"))]
    Guide,
}

#[derive(Subcommand, Debug)]
pub enum MemoryCommand {
    #[command(about = tr("help-memory-add"))]
    Add {
        title: String,
        text: String,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    #[command(about = tr("help-memory-promote"))]
    Promote { topic: String, run: String },
    #[command(about = tr("help-memory-list"))]
    List {
        #[arg(long, default_value = "")]
        query: String,
    },
    #[command(about = tr("help-memory-show"))]
    Show { id: String },
    #[command(about = tr("help-memory-edit"))]
    Edit {
        id: String,
        title: String,
        text: String,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    #[command(about = tr("help-memory-remove"))]
    Remove { id: String },
}

#[derive(Subcommand, Debug)]
pub enum ServerCommands {
    #[command(about = tr("help-server-new"))]
    New {
        #[arg(help = tr("help-host"))]
        host: Option<String>,
        #[arg(help = tr("help-alias"))]
        #[arg(short, long, action = clap::ArgAction::Append)]
        alias: Vec<String>,
        #[arg(help = tr("help-identity"))]
        #[arg(short, long)]
        identity: Option<String>,
        #[arg(help = tr("help-env"))]
        #[arg(short, long, action = clap::ArgAction::Append)]
        env: Vec<String>,
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-server-delete"))]
    Delete {
        #[arg(help = tr("help-server-name"))]
        name: Option<String>,
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-server-list"))]
    List,
    #[command(about = tr("help-server-clear"))]
    Clear {
        #[arg(help = tr("help-server-name"))]
        name: Option<String>,
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-server-ssh"))]
    SSH {
        #[arg(help = tr("help-server-default"))]
        name: Option<String>,
    },
    #[command(about = tr("help-server-copy"))]
    CopyId {
        #[arg(help = tr("help-server-default"))]
        name: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SessionCommands {
    #[command(about = tr("help-session-new"))]
    New {
        #[arg(help = tr("help-new-session-name"))]
        name: Option<String>,
        #[arg(help = tr("help-server-name"))]
        #[arg(short, long)]
        server: Option<String>,
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-session-switch"))]
    Switch {
        #[arg(help = tr("help-session-name"))]
        name: Option<String>,
    },
    #[command(about = tr("help-session-delete"))]
    Delete {
        #[arg(help = tr("help-session-name"))]
        name: Option<String>,
        #[arg(help = tr("help-yes"))]
        #[arg(short, long)]
        yes: bool,
    },
    #[command(about = tr("help-session-list"))]
    List,
}
