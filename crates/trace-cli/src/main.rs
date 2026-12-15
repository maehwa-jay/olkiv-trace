//! Headless access to the same crates the desktop app uses.

use std::process::ExitCode;

use trace_core::AppInfo;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--version"] => {
            let info = AppInfo::current();
            println!("trace-cli {} ({} {})", info.version, info.os, info.arch);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: trace-cli --version");
            ExitCode::from(2)
        }
    }
}
