use std::path::PathBuf;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

use crate::{Result, worktree::Service};

#[derive(Debug, Parser)]
#[command(name = "agentwt", version, about)]
pub struct Cli {
    #[arg(long, global = true)]
    pub git: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Init(InitArgs),
    Start(StartArgs),
    List(ListArgs),
    Open(OpenArgs),
    Sync(SyncArgs),
    Stop(StopArgs),
    Cleanup(CleanupArgs),
    Doctor(DoctorArgs),
    Completions(CompletionsArgs),
    #[command(name = "_run", hide = true)]
    Run(RunArgs),
}

#[derive(Debug, Args)]
pub struct InitArgs {
    #[arg(long)]
    pub global: bool,
    #[arg(long)]
    pub dry_run: bool,
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct StartArgs {
    pub name: String,
    #[arg(long)]
    pub base: Option<String>,
    #[arg(long)]
    pub remote: Option<String>,
    #[arg(long)]
    pub agent: Option<String>,
    #[arg(long)]
    pub terminal: Option<String>,
    #[arg(long)]
    pub no_launch: bool,
    #[arg(long)]
    pub allow_dirty: bool,
    #[arg(long)]
    pub dry_run: bool,
    #[arg(last = true, allow_hyphen_values = true)]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub status: bool,
}

#[derive(Debug, Args)]
pub struct OpenArgs {
    pub name: String,
    #[arg(long)]
    pub agent: bool,
    #[arg(last = true, allow_hyphen_values = true)]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct SyncArgs {
    pub name: Option<String>,
    #[arg(long, conflicts_with = "name")]
    pub all: bool,
    #[arg(long)]
    pub base: Option<String>,
    #[arg(long)]
    pub remote: Option<String>,
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct StopArgs {
    pub name: String,
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CleanupMode {
    Merged,
    PruneOrphans,
}

#[derive(Debug, Args)]
pub struct CleanupArgs {
    pub name: Option<String>,
    #[arg(long)]
    pub merged: bool,
    #[arg(long)]
    pub prune_orphans: bool,
    #[arg(long)]
    pub keep_branch: bool,
    #[arg(long)]
    pub force_unmerged: bool,
    #[arg(long)]
    pub force_dirty: bool,
    #[arg(long)]
    pub yes: bool,
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct DoctorArgs {
    #[arg(long)]
    pub repair: bool,
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    pub session_id: String,
    #[arg(last = true, allow_hyphen_values = true)]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

pub fn run(cli: Cli) -> Result<()> {
    if let Command::Completions(args) = &cli.command {
        clap_complete::generate(
            args.shell,
            &mut Cli::command(),
            "agentwt",
            &mut std::io::stdout(),
        );
        return Ok(());
    }
    let service = Service::discover(cli.git)?;
    match cli.command {
        Command::Init(a) => service.init(a),
        Command::Start(a) => service.start(a),
        Command::List(a) => service.list(a),
        Command::Open(a) => service.open(a),
        Command::Sync(a) => service.sync(a),
        Command::Stop(a) => service.stop(a),
        Command::Cleanup(a) => service.cleanup(a),
        Command::Doctor(a) => service.doctor(a),
        Command::Completions(_) => unreachable!(),
        Command::Run(a) => service.run_agent(a),
    }
}
