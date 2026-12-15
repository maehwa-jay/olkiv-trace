//! Lets `scripts/loopback-check.py` operate the window of a debug build and read what the
//! UI received. Release builds do not contain this file.
//!
//! The script writes one command per line to the standard input of the app. The only
//! value it can pass is a port, and the address is always 127.0.0.1.

use std::io::{self, BufRead};
use std::num::NonZeroU16;
use std::thread;

use tauri::{AppHandle, Builder, Manager, Runtime, plugin};

const ENABLE: &str = "OLKIV_TRACE_LOOPBACK_CHECK";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    /// Enters 127.0.0.1 and the port, and presses Start.
    Start(NonZeroU16),
    /// Presses Stop.
    Stop,
    /// Selects the newest packet in the table.
    Select,
    /// Shows the live position instead of the selected packet.
    Live,
    /// Reports the texts on the screen.
    Screen,
    /// Reports and removes the collected log entries.
    Log,
    Quit,
}

fn parse(line: &str) -> Option<Command> {
    let words: Vec<_> = line.split_whitespace().collect();
    Some(match words[..] {
        ["start", port] => Command::Start(port.parse().ok()?),
        ["stop"] => Command::Stop,
        ["select"] => Command::Select,
        ["live"] => Command::Live,
        ["screen"] => Command::Screen,
        ["log"] => Command::Log,
        ["quit"] => Command::Quit,
        _ => return None,
    })
}

/// Does nothing unless the environment asks for the check.
pub fn attach<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    if std::env::var_os(ENABLE).is_none() {
        return builder;
    }
    builder.plugin(
        plugin::Builder::<R>::new("loopback-check")
            .js_init_script(include_str!("loopback_check.js"))
            .setup(|app, _| {
                let app = app.clone();
                thread::spawn(move || obey(&app));
                Ok(())
            })
            .build(),
    )
}

/// Each command is answered by one line, `[check] <JSON>`, except `quit`.
fn obey<R: Runtime>(app: &AppHandle<R>) {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let script = match parse(&line) {
            Some(Command::Start(port)) => format!("traceCheck.start({port})"),
            Some(Command::Stop) => "traceCheck.stop()".into(),
            Some(Command::Select) => "traceCheck.select()".into(),
            Some(Command::Live) => "traceCheck.live()".into(),
            Some(Command::Screen) => "traceCheck.screen()".into(),
            Some(Command::Log) => "traceCheck.log.splice(0)".into(),
            Some(Command::Quit) => break,
            None => {
                println!("[check] \"unknown command\"");
                continue;
            }
        };
        let window = app.get_webview_window("main");
        let sent = window
            .map(|window| window.eval_with_callback(script, |answer| println!("[check] {answer}")));
        if !matches!(sent, Some(Ok(()))) {
            println!("[check] \"no window\"");
        }
    }
    // Also when the script has died and its end of the pipe is closed.
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_port_can_be_passed() {
        let port = NonZeroU16::new(45_127).unwrap();
        assert_eq!(parse("start 45127"), Some(Command::Start(port)));
        assert_eq!(parse("log"), Some(Command::Log));
        for line in [
            "",
            "start",
            "start 0",
            "start 65536",
            "start 192.0.2.1 45127",
            "start 1);alert(1",
            "stop now",
            "eval 1",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
