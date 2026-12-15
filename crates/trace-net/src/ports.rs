//! Names the programs that hold a UDP port. Reads only, and never touches a program.

use std::ffi::{CStr, c_int, c_void};
use std::mem::{size_of, size_of_val, zeroed};

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct PortOwner {
    pub pid: u32,
    /// As macOS shortens it. `None` when it does not tell.
    pub name: Option<String>,
}

/// From `<sys/proc_info.h>`, which the `libc` crate does not cover completely. The test
/// below compares them with a real socket.
const PROC_PIDFDSOCKETINFO: c_int = 3;
const SOCKET_INFO_SIZE: usize = 792;
const PROTOCOL_AT: usize = 180;
const KIND_AT: usize = 256;
const LOCAL_PORT_AT: usize = 264 + 4;
const SOCKINFO_IN: c_int = 1;

/// Programs with an open UDP socket on this port. macOS shows an ordinary user only the
/// sockets of their own programs, so an empty list does not mean that the port is free.
pub fn udp_owners(port: u16) -> Vec<PortOwner> {
    let mut owners: Vec<_> = pids()
        .into_iter()
        .filter(|&pid| sockets(pid).any(|socket| holds(pid, socket, port)))
        .map(|pid| PortOwner {
            pid: pid.unsigned_abs(),
            name: name(pid),
        })
        .collect();
    owners.sort();
    owners
}

fn pids() -> Vec<c_int> {
    // SAFETY: without a buffer, the call returns the number of processes.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    // Some more, for programs that start in the meantime.
    let mut pids = vec![0; usize::try_from(count).unwrap_or(0) + 64];
    // SAFETY: the buffer is writable for the stated number of bytes.
    let count = unsafe {
        libc::proc_listallpids(pids.as_mut_ptr().cast(), size_of_val(&pids[..]) as c_int)
    };
    pids.truncate(usize::try_from(count).unwrap_or(0));
    pids
}

/// File descriptors of the process that are sockets. Empty for another user's process.
fn sockets(pid: c_int) -> impl Iterator<Item = c_int> {
    const ENTRY: usize = size_of::<libc::proc_fdinfo>();
    let list = |buffer: *mut c_void, size: usize| {
        // SAFETY: both callers pass a buffer of `size` writable bytes, or none.
        let used =
            unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, buffer, size as c_int) };
        usize::try_from(used).unwrap_or(0) / ENTRY
    };
    let room = list(std::ptr::null_mut(), 0);
    // SAFETY: the entries are plain integers, for which all zeroes is valid.
    let mut entries: Vec<libc::proc_fdinfo> = vec![unsafe { zeroed() }; room];
    let used = match room {
        0 => 0,
        _ => list(entries.as_mut_ptr().cast(), room * ENTRY),
    };
    entries.truncate(used);
    entries
        .into_iter()
        .filter(|entry| entry.proc_fdtype == libc::PROX_FDTYPE_SOCKET as u32)
        .map(|entry| entry.proc_fd)
}

fn holds(pid: c_int, socket: c_int, port: u16) -> bool {
    // u64 gives the buffer the alignment of the C struct.
    let mut info = [0_u64; SOCKET_INFO_SIZE / 8];
    // SAFETY: the buffer is writable for the stated number of bytes.
    let used = unsafe {
        libc::proc_pidfdinfo(
            pid,
            socket,
            PROC_PIDFDSOCKETINFO,
            info.as_mut_ptr().cast(),
            SOCKET_INFO_SIZE as c_int,
        )
    };
    if used != SOCKET_INFO_SIZE as c_int {
        return false;
    }
    let int_at = |at: usize| {
        let word = info[at / 8].to_ne_bytes();
        c_int::from_ne_bytes(word[at % 8..at % 8 + 4].try_into().expect("four bytes"))
    };
    int_at(KIND_AT) == SOCKINFO_IN
        && int_at(PROTOCOL_AT) == libc::IPPROTO_UDP
        // Two bytes in network order inside an int.
        && int_at(LOCAL_PORT_AT) == c_int::from(port.to_be())
}

fn name(pid: c_int) -> Option<String> {
    let mut name = [0_u8; 256];
    // SAFETY: the buffer is writable for the stated number of bytes.
    let length = unsafe { libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32) };
    if length <= 0 {
        return None;
    }
    let text = CStr::from_bytes_until_nul(&name).ok()?;
    Some(text.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, UdpSocket};

    use super::*;

    #[test]
    fn a_real_socket_is_found_until_it_is_closed() {
        let me = std::process::id();
        let pids = |port| -> Vec<u32> { udp_owners(port).iter().map(|owner| owner.pid).collect() };
        for address in ["127.0.0.1:0", "0.0.0.0:0", "[::]:0"] {
            let socket = UdpSocket::bind(address).unwrap();
            let port = socket.local_addr().unwrap().port();
            assert_eq!(pids(port), [me], "{address}");
            let owner = &udp_owners(port)[0];
            let program = std::env::current_exe().unwrap();
            let program = program.file_name().unwrap().to_string_lossy().into_owned();
            let name = owner.name.as_deref().unwrap();
            assert!(!name.is_empty() && program.starts_with(name), "{name}");
            drop(socket);
            assert!(pids(port).is_empty(), "{address}");
        }
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(pids(tcp.local_addr().unwrap().port()).is_empty());
    }
}
