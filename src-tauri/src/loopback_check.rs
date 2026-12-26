//! Lets `scripts/loopback-check.py` operate the window of a debug build and read what the
//! UI received. Release builds do not contain this file.
//!
//! The script writes one command per line to the standard input of the app. The only
//! values it can pass are a port and one of three rates, and the address is always
//! 127.0.0.1.

use std::io::{self, BufRead};
use std::num::NonZeroU16;
use std::thread;

use block2::RcBlock;
use objc2_app_kit::NSImage;
use objc2_foundation::{MainThreadMarker, NSDataBase64EncodingOptions, NSError, NSPoint, NSRect};
use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
use tauri::{AppHandle, Builder, LogicalSize, Manager, Runtime, WebviewWindow, plugin};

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
    /// Presses Record.
    Record,
    /// Presses the button of the other mode, which loads the page again.
    Demo,
    LiveMode,
    /// Chooses the other language than English.
    Korean,
    /// Makes the sidebar wider by one step.
    Widen,
    /// Opens the list of saved profiles.
    Profiles,
    /// Reports what every store of the UI holds.
    Stores,
    /// Reports the texts on the screen.
    Screen,
    /// Reports and removes the collected log entries.
    Log,
    /// Sets the smaller of the two approved window sizes.
    Small,
    /// Reports the page as WebKit draws it, as a TIFF in Base64. Unlike a screenshot this
    /// needs no permission and works while the screen is off.
    Picture,
    /// Enters a test signal of ten seconds from and to 127.0.0.1, and asks for its plan.
    Generate(NonZeroU16, &'static str),
    /// The same for the longest time and the highest rate that the app allows.
    GenerateLong(NonZeroU16),
    /// Enters 127.0.0.1 for a continuous ping, and asks for its approval.
    Ping,
    /// Approves the ping.
    ApprovePing,
    /// States that the network is a safe one, and presses Send.
    Approve,
    /// Presses the stop button of the banner.
    EndSignal,
    /// Reports the test generator.
    Signal,
    /// Opens the screen with the packet table.
    CaptureView,
    /// Loads the page again.
    Reload,
    /// Presses OK in the note of the first start.
    UpdateIntro,
    /// Presses Check now in the update panel.
    UpdateCheck,
    /// Presses Install in the update notice.
    UpdateInstall,
    /// Presses Restart now.
    UpdateRestart,
    /// Reports the update store and texts.
    UpdateState,
    Quit,
}

fn parse(line: &str) -> Option<Command> {
    let words: Vec<_> = line.split_whitespace().collect();
    Some(match words[..] {
        ["start", port] => Command::Start(port.parse().ok()?),
        ["stop"] => Command::Stop,
        ["select"] => Command::Select,
        ["live"] => Command::Live,
        ["record"] => Command::Record,
        ["demo"] => Command::Demo,
        ["live-mode"] => Command::LiveMode,
        ["korean"] => Command::Korean,
        ["widen"] => Command::Widen,
        ["profiles"] => Command::Profiles,
        ["stores"] => Command::Stores,
        ["screen"] => Command::Screen,
        ["log"] => Command::Log,
        ["small"] => Command::Small,
        ["picture"] => Command::Picture,
        ["generate", port, rate] => {
            let rate = ["50", "59.94", "60"]
                .into_iter()
                .find(|known| *known == rate)?;
            Command::Generate(port.parse().ok()?, rate)
        }
        ["generate-long", port] => Command::GenerateLong(port.parse().ok()?),
        ["ping"] => Command::Ping,
        ["approve-ping"] => Command::ApprovePing,
        ["approve"] => Command::Approve,
        ["end-signal"] => Command::EndSignal,
        ["signal"] => Command::Signal,
        ["capture-view"] => Command::CaptureView,
        ["reload"] => Command::Reload,
        ["update-intro"] => Command::UpdateIntro,
        ["update-check"] => Command::UpdateCheck,
        ["update-install"] => Command::UpdateInstall,
        ["update-restart"] => Command::UpdateRestart,
        ["update-state"] => Command::UpdateState,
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

fn picture<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.with_webview(|webview| {
        let main = MainThreadMarker::new().expect("Tauri runs this on the main thread");
        let answer = RcBlock::new(|image: *mut NSImage, _: *mut NSError| {
            // SAFETY: WebKit passes an image that lives during this call, or null.
            let tiff = unsafe { image.as_ref() }.and_then(|image| image.TIFFRepresentation());
            let text = tiff.map(|tiff| {
                tiff.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty())
                    .to_string()
            });
            println!("[check] \"{}\"", text.unwrap_or_default());
        });
        // SAFETY: on macOS this pointer is the WKWebView of the window.
        unsafe {
            let view = &*webview.inner().cast::<WKWebView>();
            // The view reaches under the title bar, the page does not.
            let page = NSRect::new(NSPoint::ZERO, view.safeAreaRect().size);
            let area = WKSnapshotConfiguration::new(main);
            area.setRect(page);
            view.takeSnapshotWithConfiguration_completionHandler(Some(&area), &answer);
        }
    })
}

/// Each command is answered by one line, `[check] <JSON>`, except `quit`.
fn obey<R: Runtime>(app: &AppHandle<R>) {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let script = match parse(&line) {
            Some(Command::Start(port)) => format!("traceCheck.start({port})"),
            Some(Command::Stop) => "traceCheck.stop()".into(),
            Some(Command::Select) => "traceCheck.select()".into(),
            Some(Command::Live) => "traceCheck.live()".into(),
            Some(Command::Record) => "traceCheck.record()".into(),
            Some(Command::Demo) => "traceCheck.mode(1)".into(),
            Some(Command::LiveMode) => "traceCheck.mode(0)".into(),
            Some(Command::Korean) => "traceCheck.korean()".into(),
            Some(Command::Widen) => "traceCheck.widen()".into(),
            Some(Command::Profiles) => "traceCheck.profiles()".into(),
            Some(Command::Stores) => "traceCheck.stores?.() ?? null".into(),
            Some(Command::Screen) => "traceCheck.screen()".into(),
            Some(Command::Log) => "traceCheck.log.splice(0)".into(),
            Some(Command::Generate(port, rate)) => {
                format!("traceCheck.generate({port}, \"{rate}\")")
            }
            Some(Command::GenerateLong(port)) => {
                format!("traceCheck.generate({port}, \"120\", \"600\")")
            }
            Some(Command::Ping) => "traceCheck.ping()".into(),
            Some(Command::ApprovePing) => "traceCheck.approvePing()".into(),
            Some(Command::Approve) => "traceCheck.approve()".into(),
            Some(Command::EndSignal) => "traceCheck.endSignal()".into(),
            Some(Command::Signal) => "traceCheck.signal()".into(),
            Some(Command::CaptureView) => "traceCheck.captureView()".into(),
            Some(Command::Reload) => "traceCheck.reload()".into(),
            Some(Command::UpdateIntro) => "traceCheck.updateIntro()".into(),
            Some(Command::UpdateCheck) => "traceCheck.updateCheck()".into(),
            Some(Command::UpdateInstall) => "traceCheck.updateInstall()".into(),
            Some(Command::UpdateRestart) => "traceCheck.updateRestart()".into(),
            Some(Command::UpdateState) => "traceCheck.updateState()".into(),
            Some(Command::Small) => {
                let resized = app
                    .get_webview_window("main")
                    .map(|window| window.set_size(LogicalSize::new(1280, 800)));
                println!("[check] {}", matches!(resized, Some(Ok(()))));
                continue;
            }
            Some(Command::Picture) => {
                let asked = app
                    .get_webview_window("main")
                    .map(|window| picture(&window));
                if !matches!(asked, Some(Ok(()))) {
                    println!("[check] \"\"");
                }
                continue;
            }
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
    fn only_a_port_and_a_known_rate_can_be_passed() {
        let port = NonZeroU16::new(45_127).unwrap();
        assert_eq!(parse("start 45127"), Some(Command::Start(port)));
        assert_eq!(parse("log"), Some(Command::Log));
        assert_eq!(
            parse("generate 45127 59.94"),
            Some(Command::Generate(port, "59.94"))
        );
        for line in [
            "",
            "start",
            "start 0",
            "start 65536",
            "start 192.0.2.1 45127",
            "start 1);alert(1",
            "stop now",
            "eval 1",
            "generate 45127",
            "generate 0 60",
            "generate 45127 61",
            "generate 192.0.2.1 45127 60",
            "generate 45127 60);alert(1",
            "approve 192.0.2.1",
            "generate-long 45127 60",
            "ping 192.0.2.1",
            "approve-ping 1",
            "update-check http://192.0.2.1",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
