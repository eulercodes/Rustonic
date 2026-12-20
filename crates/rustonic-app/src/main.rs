mod cli;
mod gui;
// Not every colour token is used by a screen yet.
#[allow(dead_code)]
mod theme;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();

    let result = match words.as_slice() {
        ["--help" | "-h" | "help"] => {
            print!(
                "{}",
                cli::USAGE.replace("{version}", env!("CARGO_PKG_VERSION"))
            );
            Ok(())
        }
        ["--version" | "-V"] => {
            println!("Rustonic {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["devices"] => cli::devices(),
        ["tone"] => cli::tone(),
        ["play", file] => cli::play(Path::new(file)),
        ["render", input, output] => cli::render(Path::new(input), Path::new(output)),
        files if files.iter().all(|f| !f.starts_with('-')) => {
            gui::run(files.iter().map(PathBuf::from).collect())
        }
        _ => Err("unknown command; run `rustonic --help`".to_string()),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
