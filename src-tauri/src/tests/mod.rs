//! Command tests through Tauri's real IPC handler and the shipped capability file, with a
//! mock window system. Packets are sent to 127.0.0.1 only.

mod capture;
mod changes;
mod contracts;
mod generators;
mod permissions;
mod profiles;
mod recordings;
mod relays;
mod scans;
mod snapshots;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};

use trace_capture::folder::Folder;
use trace_capture::generator::GeneratorGate;

use crate::capture::Sessions;
use crate::change::Changes;
use trace_capture::relay::{MacGate, RelayGate};

use crate::commands::{Generators, Profiles, Relays};
use crate::snapshots::Snapshots;
use crate::update::Updates;

use changes::FakeMac;
use relays::LoopbackGate;

/// The app as shipped, except for the window system, the profile directory, the rules for
/// relays and the access to the network settings. No test can reach the settings of this
/// Mac, and a relay stays on 127.0.0.1.
struct TestApp {
    app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    /// Channel messages in the order in which the UI would get them.
    batches: Receiver<Value>,
    mac: FakeMac,
}

impl TestApp {
    fn new() -> Self {
        Self::with_profiles(Path::new("/nonexistent/unused"))
    }

    fn with_profiles(dir: &Path) -> Self {
        Self::with_mac(dir, FakeMac::default())
    }

    fn with_mac(dir: &Path, mac: FakeMac) -> Self {
        Self::build(dir, mac, LoopbackGate("lo0"))
    }

    fn with_gate(gate: impl RelayGate) -> Self {
        let dir = Path::new("/nonexistent/unused");
        Self::build(dir, FakeMac::default(), gate)
    }

    fn build(dir: &Path, mac: FakeMac, gate: impl RelayGate) -> Self {
        Self::build_with_generator(dir, mac, gate, MacGate::default())
    }

    /// The gate of the app allows a test signal to 127.0.0.1, so most tests can use it.
    fn build_with_generator(
        dir: &Path,
        mac: FakeMac,
        gate: impl RelayGate,
        generator_gate: impl GeneratorGate,
    ) -> Self {
        let (sender, batches) = channel();
        let sessions = Sessions::default();
        let app = crate::with_commands(mock_builder())
            .manage(Profiles::new(dir.to_owned()))
            .manage(Snapshots::new(dir.to_owned()))
            .manage(Folder::new(dir.join("recordings")))
            .manage(Updates::new(dir.to_owned()))
            .manage(sessions.clone())
            .manage(Relays::new(gate))
            .manage(Generators::new(generator_gate))
            .manage(Changes::new(
                dir.to_owned(),
                {
                    let mac = mac.clone();
                    move || Box::new(mac.clone())
                },
                sessions,
            ))
            .channel_interceptor(move |_, _, _, body| {
                let InvokeResponseBody::Json(json) = body else {
                    panic!("batches are JSON");
                };
                let _ = sender.send(serde_json::from_str(json).unwrap());
                true
            })
            .build(crate::context())
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self {
            app,
            window,
            batches,
            mac,
        }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, Value> {
        call(&self.window, command, args)
    }

    fn sessions(&self) -> Sessions {
        self.app.state::<Sessions>().inner().clone()
    }

    fn start(&self, source: Value) -> Result<u64, Value> {
        self.start_expecting(source, Value::Null)
    }

    fn start_expecting(&self, source: Value, expected_rate: Value) -> Result<u64, Value> {
        let request = json!({ "source": source, "expectedRate": expected_rate });
        let args = json!({ "request": request, "onBatch": "__CHANNEL__:1" });
        self.call("start_capture", args)
            .map(|id| id.as_u64().unwrap())
    }

    fn batch(&self) -> Value {
        self.batches
            .recv_timeout(Duration::from_secs(5))
            .expect("a batch within five seconds")
    }

    fn ack(&self, batch: &Value) {
        let args = json!({ "sessionId": batch["stats"]["sessionId"], "batch": batch["batch"] });
        assert_eq!(self.call("ack_batch", args), Ok(Value::Null));
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        self.app.state::<Sessions>().stop_all();
    }
}

fn call(window: &WebviewWindow<MockRuntime>, command: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: command.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

/// An empty directory that is removed again.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("olkiv-trace-test-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
