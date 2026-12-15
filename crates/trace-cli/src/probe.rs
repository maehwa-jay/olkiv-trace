//! `trace-cli probe`: one approved ping or scan. Prints the offer, then the report.

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use trace_net::scan::{ScanError, ScanReport, ScanRequest, ScanState, Scanner};

use crate::{listen::print, report};

/// The offer as the operator sees it. The token is left out: it ends with this process.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    interface: String,
    addresses: Vec<std::net::Ipv4Addr>,
    excluded: Vec<std::net::Ipv4Addr>,
}

pub fn run(interface: &str, range: &str, approved: bool) -> ExitCode {
    report(probe(interface, range, approved))
}

fn probe(interface: &str, range: &str, approved: bool) -> Result<ScanReport, ScanError> {
    let mut scanner = Scanner::default();
    let offer = scanner.offer(&ScanRequest {
        interface: interface.into(),
        range: range.into(),
    })?;
    print(&Preview {
        interface: offer.interface,
        addresses: offer.targets.addresses,
        excluded: offer.targets.excluded,
    });
    if !approved {
        return Err(ScanError::ApprovalRequired);
    }
    scanner.start(&offer.token)?;
    loop {
        let report = scanner.report().ok_or(ScanError::WorkerFailed)?;
        match report.state {
            ScanState::Running => thread::sleep(Duration::from_millis(20)),
            ScanState::Failed { error } => return Err(error),
            ScanState::Completed | ScanState::Cancelled => return Ok(report),
        }
    }
}
