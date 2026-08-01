use clap::Parser;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    if let Err(error) = agentwt::cli::run(agentwt::cli::Cli::parse()) {
        eprintln!("error: {error}");
        std::process::exit(error.exit_code());
    }
}
