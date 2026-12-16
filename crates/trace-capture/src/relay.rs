//! One-way relay: hands what a Direct UDP session receives on to one other device.
//!
//! A relay is off until [`RelayDesk::plan`] has checked the path, the user has confirmed
//! it, and [`Relay::begin`] was called. It belongs to one session and one run of it: the
//! end of the capture, a hold for an adapter change, and the loss of an address or an
//! adapter all stop it, and nothing here starts it again.
//!
//! The payload is sent exactly as it was received, once. The capture thread only puts a
//! copy into a bounded queue, before it does anything else with the packet, so neither
//! the UI nor the disk can delay a send, and a slow send cannot delay the capture.
//!
//! Sending from this Mac says nothing about the destination: UDP reports no receipt.

pub(crate) mod gate;

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Serialize;

pub use gate::{
    Field, MacGate, PLAN_LIFETIME, PreparedRelay, RelayDesk, RelayError, RelayGate, RelayPath,
    RelayPlan, RelayRequest, check_path,
};

/// With the largest UDP payloads this bounds the queue to 16 MiB.
pub const QUEUE_DATAGRAMS: usize = 256;
/// How often the path is checked again while a relay runs.
const WATCH_INTERVAL: Duration = Duration::from_millis(250);
/// Checks in a row that may fail to read the state of this Mac. After that, nobody knows
/// where the datagrams go.
const UNREADABLE_LIMIT: u32 = 4;
/// Upper bound on how long the sending thread overlooks the end of its relay.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Where a relay sends. Dropping it releases the socket.
pub trait Outlet: Send + 'static {
    /// The address and port that the destination sees.
    fn local(&self) -> SocketAddrV4;
    /// Sends one datagram without waiting for room.
    fn send(&mut self, payload: &[u8]) -> io::Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RelayState {
    Running,
    Stopped { reason: StopReason },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StopReason {
    /// By the user.
    Requested,
    CaptureEnded,
    /// The settings of an adapter that it used were about to change.
    AdapterChange,
    /// The path is not what the user confirmed any more.
    PathLost {
        error: RelayError,
    },
    WorkerFailed,
}

/// Counters since the start of this relay. Every datagram that arrived while it ran is in
/// exactly one of `sent`, `send_errors`, `filtered` and `queue_drops`, or still queued.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayStatus {
    #[serde(flatten)]
    pub state: RelayState,
    pub path: RelayPath,
    /// Chosen by the OS.
    pub source_port: u16,
    /// Datagrams that macOS accepted for sending. Not a receipt of the destination.
    pub sent: u64,
    pub sent_bytes: u64,
    pub send_errors: u64,
    pub last_send_error: Option<i32>,
    /// Came from another address than the allowed sender.
    pub filtered: u64,
    /// Did not fit in the queue, or were still waiting at the stop.
    pub queue_drops: u64,
}

/// The connection between a session and its relay. Clones share the same relay.
#[derive(Clone, Default)]
pub struct Relay(Arc<Mutex<Slot>>);

#[derive(Default)]
struct Slot {
    /// The session is receiving. A relay that began while it is held would start to send
    /// on its own later.
    open: bool,
    active: Option<Active>,
    last: Option<Arc<Shared>>,
}

struct Active {
    queue: SyncSender<Vec<u8>>,
    /// Dropping it ends the watch.
    alive: Sender<()>,
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared {
    local: SocketAddrV4,
    status: Mutex<RelayStatus>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, RelayStatus> {
        self.status
            .lock()
            .expect("no code panics while holding the lock")
    }

    /// The first reason stays.
    fn end(&self, reason: StopReason) {
        let mut status = self.lock();
        if status.state == RelayState::Running {
            status.state = RelayState::Stopped { reason };
        }
    }
}

impl Relay {
    /// Sends from now on. The caller states with `prepared` that the user has confirmed
    /// the path.
    pub fn begin(&self, prepared: PreparedRelay) -> Result<RelayStatus, RelayError> {
        let PreparedRelay {
            path,
            outlet,
            watch,
            ..
        } = prepared;
        let mut slot = self.lock();
        if !slot.open {
            return Err(RelayError::NoCapture);
        }
        if let Some(active) = &slot.active {
            if active.shared.lock().state == RelayState::Running {
                return Err(RelayError::AlreadyRunning);
            }
            // It ended on its own, so its threads are on their way out.
            slot.active.take().into_iter().for_each(Active::finish);
        }

        let local = outlet.local();
        let status = RelayStatus {
            state: RelayState::Running,
            path,
            source_port: local.port(),
            sent: 0,
            sent_bytes: 0,
            send_errors: 0,
            last_send_error: None,
            filtered: 0,
            queue_drops: 0,
        };
        let shared = Arc::new(Shared {
            local,
            status: Mutex::new(status.clone()),
        });
        let (queue, datagrams) = sync_channel(QUEUE_DATAGRAMS);
        let (alive, ended) = channel();
        let forwarder = spawn("trace-relay", {
            let shared = Arc::clone(&shared);
            move || forward(outlet, &datagrams, &shared)
        })?;
        let watcher = spawn("trace-relay-watch", {
            let shared = Arc::clone(&shared);
            move || self::watch(watch, &ended, &shared)
        });
        let watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                shared.end(StopReason::WorkerFailed);
                drop(queue);
                let _ = forwarder.join();
                return Err(error);
            }
        };
        slot.last = Some(Arc::clone(&shared));
        slot.active = Some(Active {
            queue,
            alive,
            shared,
            threads: vec![forwarder, watcher],
        });
        Ok(status)
    }

    /// Returns after the last datagram was sent and the socket is released. Harmless
    /// without a relay.
    pub fn stop(&self, reason: StopReason) -> Option<RelayStatus> {
        // The capture thread must not wait for the end, so the lock is released first.
        let active = {
            let mut slot = self.lock();
            if let Some(active) = &slot.active {
                active.shared.end(reason);
            }
            slot.active.take()
        };
        active.into_iter().for_each(Active::finish);
        self.status()
    }

    /// The running or the last relay of this session.
    pub fn status(&self) -> Option<RelayStatus> {
        let last = self.lock().last.clone();
        last.map(|shared| shared.lock().clone())
    }

    /// Whether a running relay sends from this address or receives on it.
    pub fn uses_address(&self, address: Ipv4Addr) -> bool {
        self.running()
            .is_some_and(|path| path.source == address || *path.listen.ip() == address)
    }

    /// Whether a running relay sends or receives through this interface.
    pub fn uses_interface(&self, interface: &str) -> bool {
        self.running()
            .is_some_and(|path| path.interface == interface || path.receive_interface == interface)
    }

    fn running(&self) -> Option<RelayPath> {
        let status = self.status()?;
        (status.state == RelayState::Running).then_some(status.path)
    }

    /// The session receives from now on.
    pub(crate) fn open(&self) {
        self.lock().open = true;
    }

    /// The session does not receive any more.
    pub(crate) fn close(&self, reason: StopReason) {
        self.lock().open = false;
        self.stop(reason);
    }

    /// For every datagram that the session receives. Never waits for a send.
    pub(crate) fn offer(&self, src: SocketAddrV4, payload: &[u8]) {
        let slot = self.lock();
        let Some(Active { queue, shared, .. }) = &slot.active else {
            return;
        };
        // Held until the datagram is queued, so that none is missed by the count at the end.
        let mut status = shared.lock();
        if status.state != RelayState::Running {
            return;
        }
        // A datagram of the relay itself would go round forever.
        if *src.ip() != status.path.sender || src == shared.local {
            status.filtered += 1;
        } else if queue.try_send(payload.to_vec()).is_err() {
            status.queue_drops += 1;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.0
            .lock()
            .expect("no code panics while holding the lock")
    }
}

impl Active {
    /// After the state has changed.
    fn finish(self) {
        let Self {
            queue,
            alive,
            shared,
            threads,
        } = self;
        drop((queue, alive));
        for thread in threads {
            if thread.join().is_err() {
                shared.lock().state = RelayState::Stopped {
                    reason: StopReason::WorkerFailed,
                };
            }
        }
    }
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>, RelayError> {
    thread::Builder::new()
        .name(name.into())
        .spawn(run)
        .map_err(|_| RelayError::WorkerFailed)
}

/// Sends until the relay ends.
fn forward(mut outlet: Box<dyn Outlet>, queue: &Receiver<Vec<u8>>, shared: &Shared) {
    let mut unsent = 0;
    loop {
        let payload = match queue.recv_timeout(POLL_INTERVAL) {
            Ok(payload) => Some(payload),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // After the wait, so that nothing is sent once the state has changed.
        if shared.lock().state != RelayState::Running {
            unsent += u64::from(payload.is_some());
            break;
        }
        let Some(payload) = payload else {
            continue;
        };
        let result = outlet.send(&payload);
        let mut status = shared.lock();
        match result {
            Ok(()) => {
                status.sent += 1;
                status.sent_bytes += payload.len() as u64;
            }
            Err(error) => {
                status.send_errors += 1;
                status.last_send_error = error.raw_os_error();
            }
        }
    }
    // Nothing is queued any more once the state has changed.
    unsent += queue.try_iter().count() as u64;
    shared.lock().queue_drops += unsent;
}

/// Ends the relay as soon as its path is not the confirmed one.
fn watch(mut check: gate::Watch, ended: &Receiver<()>, shared: &Shared) {
    let mut unreadable = 0;
    while ended.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
        match check() {
            Ok(()) => unreadable = 0,
            Err(error) => {
                unreadable += 1;
                if !error.is_unreadable() || unreadable >= UNREADABLE_LIMIT {
                    shared.end(StopReason::PathLost { error });
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
