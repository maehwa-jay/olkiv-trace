//! BPF filter checks that run before anything is captured.

use std::net::Ipv6Addr;

use crate::CaptureError;
use crate::frame::LinkType;
use crate::pcap::Handle;

/// Filter words that libpcap reads as keywords and never looks up.
const KEYWORDS: [&str; 25] = [
    "and",
    "or",
    "not",
    "src",
    "dst",
    "host",
    "net",
    "mask",
    "port",
    "portrange",
    "proto",
    "ether",
    "ip",
    "ip6",
    "arp",
    "icmp",
    "igmp",
    "tcp",
    "udp",
    "vlan",
    "broadcast",
    "multicast",
    "len",
    "less",
    "greater",
];

/// Compiles the filter for a link type without opening an interface.
pub fn validate_filter(filter: &str, link: LinkType) -> Result<(), CaptureError> {
    check_words(filter)?;
    Handle::for_compiling(link)?.compile(filter).map(drop)
}

/// libpcap resolves any other word as a host, network or port name, which can send a DNS
/// query. Only keywords and numbers are accepted, so that a filter never does that.
pub(crate) fn check_words(filter: &str) -> Result<(), CaptureError> {
    let mut previous = "";
    for word in filter.split(|c: char| c.is_ascii_whitespace() || "()[]<>=!&|+*/%^,".contains(c)) {
        // A minus sign before a number.
        let word = word.trim_start_matches('-');
        if word.is_empty() {
            continue;
        }
        let range = previous == "portrange" && all_numbers(word, '-', 2);
        if !(range || is_number_or_address(word) || KEYWORDS.contains(&word)) {
            return Err(CaptureError::FilterNameNotAllowed { word: word.into() });
        }
        previous = word;
    }
    Ok(())
}

fn is_number_or_address(word: &str) -> bool {
    // The separator in `udp[0:2]`, with or without its numbers, or a MAC address.
    let slice = word
        .split(':')
        .all(|part| part.is_empty() || is_number(part))
        && word.matches(':').count() == 1;
    let mac = word.split(':').count() == 6
        && word.split(':').all(|part| {
            (1..=2).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
    is_number(word)
        || (word
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
            && all_numbers(word, '.', 4))
        || slice
        || mac
        || word.parse::<Ipv6Addr>().is_ok()
}

fn all_numbers(word: &str, separator: char, max_parts: usize) -> bool {
    word.split(separator).count() <= max_parts && word.split(separator).all(is_number)
}

fn is_number(word: &str) -> bool {
    let (digits, hex) = match word.strip_prefix("0x") {
        Some(digits) => (digits, true),
        None => (word, false),
    };
    !digits.is_empty()
        && digits.bytes().all(|byte| {
            if hex {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            }
        })
}
