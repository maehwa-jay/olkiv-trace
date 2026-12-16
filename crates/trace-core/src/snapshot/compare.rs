//! Finds each difference between two configurations. What one side does not know is neither
//! the same nor changed.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

use serde::Serialize;

use super::{AdapterState, Configuration, Hop, Method, RouteState, ServiceState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub adapters: Vec<AdapterDifference>,
    pub dns: Difference<String>,
    pub routes: Vec<RouteDifference>,
    /// False when a side has no route table, so that `routes` is empty for that reason.
    pub routes_known: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DifferenceKind {
    Added,
    Removed,
    Changed,
    Same,
    /// At least one side did not report the value.
    Unknown,
}

/// Both sides of one item. `None` is unknown, an empty list is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference<T> {
    pub kind: DifferenceKind,
    pub before: Option<Vec<T>>,
    pub after: Option<Vec<T>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterDifference {
    /// From the later side, if the adapter is there.
    pub interface: Option<String>,
    pub label: Option<String>,
    pub matched: Match,
    pub kind: DifferenceKind,
    pub fields: Vec<FieldDifference>,
}

/// Why both sides are taken for the same adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Match {
    Hardware,
    /// One side has no hardware address, but both have the same macOS service.
    Service,
    /// Neither side has an identity. macOS can give the name to another adapter.
    Name,
    /// The adapter is on one side only.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldDifference {
    pub field: Field,
    /// The address or the name of the service, where an adapter can have several.
    pub key: Option<String>,
    #[serde(flatten)]
    pub difference: Difference<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Field {
    Interface,
    /// `YES` or `NO`.
    Present,
    /// `UP` or `DOWN`.
    Link,
    /// Bits per second. Only wired adapters with a link have one.
    Speed,
    Address,
    /// `DHCP`, `STATIC`, `OTHER`, or `DISABLED` for a service that is off.
    Method,
    Gateway,
    Dns,
    /// `YES` or `NO`.
    Primary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteDifference {
    pub destination: Ipv4Addr,
    pub prefix: Option<u8>,
    pub scoped: bool,
    #[serde(flatten)]
    pub difference: Difference<RouteVia>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteVia {
    pub hop: Hop,
    pub interface: Option<String>,
}

pub fn compare(before: &Configuration, after: &Configuration) -> Comparison {
    let pairs = pair(&before.adapters, &after.adapters);
    let adapters = pairs
        .iter()
        .map(|pair| adapter(pair, &before.adapters, &after.adapters))
        .collect();
    let (routes, routes_known) = match (&before.routes, &after.routes) {
        (Some(old), Some(new)) => {
            let names = Names::new(&pairs, &before.adapters, &after.adapters);
            (routes(old, new, &names), true)
        }
        _ => (Vec::new(), false),
    };
    Comparison {
        adapters,
        dns: difference(before.dns.clone(), after.dns.clone()),
        routes,
        routes_known,
    }
}

fn difference<T: PartialEq>(before: Option<Vec<T>>, after: Option<Vec<T>>) -> Difference<T> {
    let kind = match (&before, &after) {
        (None, _) | (_, None) => DifferenceKind::Unknown,
        (Some(before), Some(after)) if before == after => DifferenceKind::Same,
        (Some(before), _) if before.is_empty() => DifferenceKind::Added,
        (_, Some(after)) if after.is_empty() => DifferenceKind::Removed,
        _ => DifferenceKind::Changed,
    };
    Difference {
        kind,
        before,
        after,
    }
}

/// Positions in the two lists. At least one is set.
struct Pair {
    before: Option<usize>,
    after: Option<usize>,
    matched: Match,
}

type Rule = fn(&AdapterState, &AdapterState) -> bool;

/// Never by name while anything better is known, because names move between adapters.
fn pair(before: &[AdapterState], after: &[AdapterState]) -> Vec<Pair> {
    let mut left: Vec<Option<(usize, Match)>> = vec![None; before.len()];
    let mut used = vec![false; after.len()];
    let rules: [(Match, Rule); 3] = [
        (Match::Hardware, |a, b| {
            a.identity.is_some() && a.identity == b.identity
        }),
        (Match::Service, |a, b| {
            (a.identity.is_none() || b.identity.is_none())
                && a.services
                    .iter()
                    .any(|one| b.services.iter().any(|other| one.id == other.id))
        }),
        (Match::Name, |a, b| {
            a.identity.is_none()
                && b.identity.is_none()
                && (a.services.is_empty() || b.services.is_empty())
                && a.interface.is_some()
                && a.interface == b.interface
        }),
    ];
    for (matched, same) in rules {
        for (old, slot) in before.iter().zip(&mut left) {
            if slot.is_some() {
                continue;
            }
            let found = (0..after.len()).find(|&at| !used[at] && same(old, &after[at]));
            if let Some(at) = found {
                used[at] = true;
                *slot = Some((at, matched));
            }
        }
    }
    let known = left.iter().enumerate().map(|(at, found)| Pair {
        before: Some(at),
        after: found.map(|(at, _)| at),
        matched: found.map_or(Match::None, |(_, matched)| matched),
    });
    let new = (0..after.len()).filter(|&at| !used[at]).map(|at| Pair {
        before: None,
        after: Some(at),
        matched: Match::None,
    });
    known.chain(new).collect()
}

fn adapter(pair: &Pair, before: &[AdapterState], after: &[AdapterState]) -> AdapterDifference {
    let (old, new) = (
        pair.before.map(|at| &before[at]),
        pair.after.map(|at| &after[at]),
    );
    let fields = fields(old, new);
    let has = |kind| fields.iter().any(|field| field.difference.kind == kind);
    let kind = match (old, new) {
        (None, _) => DifferenceKind::Added,
        (_, None) => DifferenceKind::Removed,
        _ if has(DifferenceKind::Added)
            || has(DifferenceKind::Removed)
            || has(DifferenceKind::Changed) =>
        {
            DifferenceKind::Changed
        }
        _ if has(DifferenceKind::Unknown) => DifferenceKind::Unknown,
        _ => DifferenceKind::Same,
    };
    let shown = new.or(old).expect("an adapter is on one side at least");
    AdapterDifference {
        interface: shown.interface.clone(),
        label: shown.label.clone(),
        matched: pair.matched,
        kind,
        fields,
    }
}

type Values = Option<Vec<String>>;

fn one(value: impl ToString) -> Values {
    Some(vec![value.to_string()])
}

fn yes(value: bool) -> Values {
    one(if value { "YES" } else { "NO" })
}

fn fields(old: Option<&AdapterState>, new: Option<&AdapterState>) -> Vec<FieldDifference> {
    let mut fields = Vec::new();
    let mut add = |field, key: Option<String>, before: Values, after: Values| {
        // An adapter on one side only has nothing to say about what it has not.
        if before.as_ref().is_some_and(Vec::is_empty) && after.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        fields.push(FieldDifference {
            field,
            key,
            difference: difference(before, after),
        });
    };
    // The side without the adapter has none of its values, which is known.
    let read = |adapter: Option<&AdapterState>, value: fn(&AdapterState) -> Values| {
        adapter.map_or(Some(Vec::new()), value)
    };
    let mut both = |field, value: fn(&AdapterState) -> Values| {
        add(field, None, read(old, value), read(new, value));
    };
    both(Field::Interface, |adapter| {
        Some(adapter.interface.iter().cloned().collect())
    });
    both(Field::Present, |adapter| yes(adapter.present));
    both(Field::Link, |adapter| match adapter.link {
        Some(up) => one(if up { "UP" } else { "DOWN" }),
        // Hardware that is not plugged in has no link.
        None if !adapter.present => Some(Vec::new()),
        None => None,
    });
    both(Field::Speed, |adapter| match adapter.link {
        // The rate of a radio changes all the time, so it would never be the same.
        _ if !adapter.wired || !adapter.present => Some(Vec::new()),
        Some(false) => Some(Vec::new()),
        _ => adapter.speed_bps.and_then(one),
    });
    both(Field::Gateway, |adapter| {
        Some(adapter.gateways.iter().map(ToString::to_string).collect())
    });
    both(Field::Dns, |adapter| adapter.dns.clone());
    both(Field::Primary, |adapter| yes(adapter.primary));

    let addresses = |adapter: Option<&AdapterState>| {
        let all = adapter.map_or(&[][..], |adapter| &adapter.ipv4);
        all.iter().map(|one| (one.address, one.prefix)).collect()
    };
    let (before, after): (BTreeMap<_, _>, BTreeMap<_, _>) = (addresses(old), addresses(new));
    for address in keys(&before, &after) {
        let text = |side: &BTreeMap<Ipv4Addr, Option<u8>>| match side.get(&address) {
            None => Some(Vec::new()),
            Some(None) => None,
            Some(Some(prefix)) => one(format!("{address}/{prefix}")),
        };
        let key = Some(address.to_string());
        add(Field::Address, key, text(&before), text(&after));
    }

    let services = |adapter: Option<&AdapterState>| {
        let all = adapter.map_or(&[][..], |adapter| &adapter.services);
        all.iter()
            .map(|one| (one.id.clone(), one.clone()))
            .collect()
    };
    let (before, after): (BTreeMap<_, _>, BTreeMap<_, _>) = (services(old), services(new));
    for id in keys(&before, &after) {
        let shown = after.get(&id).or(before.get(&id));
        let name = shown.and_then(|service| service.name.clone());
        let text = |side: &BTreeMap<String, ServiceState>| match side.get(&id) {
            None => Some(Vec::new()),
            Some(service) => method(service),
        };
        add(
            Field::Method,
            Some(name.unwrap_or(id.clone())),
            text(&before),
            text(&after),
        );
    }
    fields
}

fn method(service: &ServiceState) -> Values {
    if !service.enabled {
        return one("DISABLED");
    }
    one(match service.method? {
        Method::Dhcp => "DHCP",
        Method::Static => "STATIC",
        Method::Other => "OTHER",
    })
}

/// Of both sides, each once and in order.
fn keys<K: Ord + Clone, V>(before: &BTreeMap<K, V>, after: &BTreeMap<K, V>) -> Vec<K> {
    let mut keys: Vec<K> = before.keys().chain(after.keys()).cloned().collect();
    keys.sort();
    keys.dedup();
    keys
}

/// One value for an adapter on both sides, whatever its name is there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Port {
    Pair(usize),
    /// Not in the list of adapters.
    Name(String),
    Unknown,
}

struct Names {
    before: BTreeMap<String, usize>,
    after: BTreeMap<String, usize>,
}

impl Names {
    fn new(pairs: &[Pair], before: &[AdapterState], after: &[AdapterState]) -> Self {
        let mut names = Self {
            before: BTreeMap::new(),
            after: BTreeMap::new(),
        };
        for (number, pair) in pairs.iter().enumerate() {
            let old = pair.before.and_then(|at| before[at].interface.clone());
            let new = pair.after.and_then(|at| after[at].interface.clone());
            names.before.extend(old.map(|name| (name, number)));
            names.after.extend(new.map(|name| (name, number)));
        }
        names
    }
}

fn port(names: &BTreeMap<String, usize>, interface: Option<&String>) -> Port {
    match interface {
        None => Port::Unknown,
        Some(name) => names
            .get(name)
            .map_or_else(|| Port::Name(name.clone()), |&pair| Port::Pair(pair)),
    }
}

/// The adapter belongs to the key of a scoped route only. An unscoped one that moves to
/// another adapter is the same route, changed.
type RouteKey = (Ipv4Addr, Option<u8>, Option<Port>);
type Ways = Vec<(Hop, Port, RouteVia)>;

fn by_key(routes: &[RouteState], names: &BTreeMap<String, usize>) -> BTreeMap<RouteKey, Ways> {
    let mut table: BTreeMap<RouteKey, Ways> = BTreeMap::new();
    for route in routes {
        let port = port(names, route.interface.as_ref());
        let key = (
            route.destination,
            route.prefix,
            route.scoped.then(|| port.clone()),
        );
        let via = RouteVia {
            hop: route.hop,
            interface: route.interface.clone(),
        };
        table.entry(key).or_default().push((route.hop, port, via));
    }
    for ways in table.values_mut() {
        ways.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    }
    table
}

fn routes(before: &[RouteState], after: &[RouteState], names: &Names) -> Vec<RouteDifference> {
    let before = by_key(before, &names.before);
    let after = by_key(after, &names.after);
    keys(&before, &after)
        .into_iter()
        .map(|key| {
            let side =
                |table: &BTreeMap<RouteKey, Ways>| table.get(&key).cloned().unwrap_or_default();
            let (old, new) = (side(&before), side(&after));
            let unknown = |ways: &Ways| {
                ways.iter().any(|(hop, port, _)| {
                    *hop == Hop::Gateway { address: None } || *port == Port::Unknown
                })
            };
            let compared = |ways: &Ways| {
                ways.iter()
                    .map(|(hop, port, _)| (*hop, port.clone()))
                    .collect()
            };
            let mut kind =
                difference::<(Hop, Port)>(Some(compared(&old)), Some(compared(&new))).kind;
            // A route that came or went did so, even if its way is not known in full.
            let both = !old.is_empty() && !new.is_empty();
            if both && (unknown(&old) || unknown(&new)) {
                kind = DifferenceKind::Unknown;
            }
            let shown = |ways: Ways| Some(ways.into_iter().map(|(_, _, via)| via).collect());
            let (destination, prefix, scope) = key;
            RouteDifference {
                destination,
                prefix,
                scoped: scope.is_some(),
                difference: Difference {
                    kind,
                    before: shown(old),
                    after: shown(new),
                },
            }
        })
        .collect()
}
