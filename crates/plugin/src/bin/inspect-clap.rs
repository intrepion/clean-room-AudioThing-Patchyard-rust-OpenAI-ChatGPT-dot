//! Explicit read-only inspection of a caller-selected directory.
use signalweft_plugin::discovery::discover;
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 1 {
        eprintln!("Usage: inspect-clap DIRECTORY (inert header inspection; never loads plugins)");
        return ExitCode::FAILURE;
    }
    match discover(&PathBuf::from(&args[0])) {
        Ok(result) => {
            for candidate in &result.candidates {
                println!(
                    "{:?} {:?} {} bytes",
                    candidate.path, candidate.kind, candidate.bytes
                );
            }
            println!(
                "{} candidate(s), {} skipped, entry limit reached: {}. No binary loaded.",
                result.candidates.len(),
                result.skipped,
                result.limited
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Directory inspection failed: {error}");
            ExitCode::FAILURE
        }
    }
}
