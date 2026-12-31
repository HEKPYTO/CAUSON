use causon::cli::Cli;
use clap::Parser;

fn main() {
    let cli = Cli::parse();
    if let Err(error) = cli.run() {
        eprintln!("{error}");
        std::process::exit(error.exit_code());
    }
}
