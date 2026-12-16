//! Reads the configuration of this Mac for a snapshot. Changes nothing and sends nothing.

use std::net::Ipv4Addr;

use trace_core::snapshot::{
    AdapterState, AddressState, Configuration, Hop, Method, RouteState, ServiceState,
};

use crate::dns::{self, DnsServers};
use crate::inventory::{
    self, Adapter, AdapterKind, InventoryError, Ipv4Method, LinkState, NicInventory,
};
use crate::route::{self, NextHop, RouteEntry};

/// Without the adapters there is nothing to compare, so only their error ends the read.
/// Routes and DNS servers that cannot be read stay unknown.
pub fn read() -> Result<Configuration, InventoryError> {
    let (inventory, routers) = inventory::read_with_routers()?;
    let dns = dns::read().ok();
    let routes = route::read().ok();
    Ok(assemble(inventory, &routers, dns, routes))
}

/// `routers` has the routers in use of every interface that exists.
pub fn assemble(
    inventory: NicInventory,
    routers: &[(String, Vec<Ipv4Addr>)],
    dns: Option<DnsServers>,
    routes: Option<Vec<RouteEntry>>,
) -> Configuration {
    let adapters = inventory.adapters.into_iter();
    Configuration {
        adapters: adapters
            .map(|one| adapter(one, routers, dns.as_ref()))
            .collect(),
        routes: routes.map(|routes| {
            let kept = routes.into_iter().filter(|route| !route.cloned);
            kept.map(route_state).collect()
        }),
        dns: dns.map(|dns| dns.general),
    }
}

fn adapter(
    adapter: Adapter,
    routers: &[(String, Vec<Ipv4Addr>)],
    dns: Option<&DnsServers>,
) -> AdapterState {
    let name = adapter.bsd_name.as_deref();
    let gateways = routers
        .iter()
        .find(|(interface, _)| Some(interface.as_str()) == name)
        .map(|(_, routers)| routers.clone())
        .unwrap_or_default();
    let servers = dns.map(|dns| {
        let mut servers: Vec<String> = Vec::new();
        for entry in &dns.interfaces {
            if Some(entry.interface.as_str()) == name {
                // Two services of one adapter often have the same servers.
                let new = entry.servers.iter().filter(|one| !servers.contains(one));
                let new: Vec<_> = new.cloned().collect();
                servers.extend(new);
            }
        }
        servers
    });
    let label = adapter
        .services
        .iter()
        .find_map(|service| service.name.clone())
        .or(adapter.hardware_name);
    AdapterState {
        identity: adapter.fingerprint,
        interface: adapter.bsd_name,
        label,
        present: adapter.present,
        wired: adapter.kind == AdapterKind::Ethernet,
        link: match adapter.link {
            LinkState::Up => Some(true),
            LinkState::Down => Some(false),
            LinkState::Unknown => None,
        },
        speed_bps: adapter.speed_bps,
        ipv4: adapter
            .ipv4
            .into_iter()
            .map(|own| AddressState {
                address: own.address,
                prefix: own.prefix,
            })
            .collect(),
        gateways,
        dns: servers,
        primary: adapter.default_route,
        services: adapter
            .services
            .into_iter()
            .map(|service| ServiceState {
                id: service.id,
                name: service.name,
                enabled: service.enabled,
                method: match service.ipv4_method {
                    Ipv4Method::Dhcp => Some(Method::Dhcp),
                    Ipv4Method::Static => Some(Method::Static),
                    Ipv4Method::Other => Some(Method::Other),
                    Ipv4Method::Unknown => None,
                },
            })
            .collect(),
    }
}

fn route_state(route: RouteEntry) -> RouteState {
    RouteState {
        destination: route.destination,
        prefix: route.prefix,
        hop: match route.next_hop {
            NextHop::Gateway { address } => Hop::Gateway { address },
            NextHop::Direct => Hop::Direct,
            NextHop::Blocked => Hop::Blocked,
        },
        interface: route.interface,
        scoped: route.scoped,
    }
}
