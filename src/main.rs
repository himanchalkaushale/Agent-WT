use clap::{CommandFactory, Parser, error::ErrorKind};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let cli = match agentwt::cli::Cli::try_parse() {
        Ok(cli) => cli,
        // `agentwt` with no arguments is a request for help, not an error.
        Err(error) if error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            if std::env::args_os().len() == 1 {
                let mut command = agentwt::cli::Cli::command();
                let _ = command.print_long_help();
                println!();
            } else {
                print!("{error}");
            }
            std::process::exit(0);
        }
        Err(error) => error.exit(),
    };
    match agentwt::cli::run(cli) {
        Ok(()) => {}
        // A supervised agent's exit status is the command's exit status. Do not
        // print an error line: the agent already reported its own failure.
        Err(agentwt::Error::AgentExit(code)) => std::process::exit(code),
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(error.exit_code());
        }
    }
}
