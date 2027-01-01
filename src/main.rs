use std::io::Write;

use causon::cli::Cli;
use clap::Parser;

fn main() {
    let cli = Cli::parse();
    if let Err(error) = cli.run() {
        let _ = writeln!(std::io::stderr().lock(), "{error}");
        std::process::exit(error.exit_code());
    }
}
