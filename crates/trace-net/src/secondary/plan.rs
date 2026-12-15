//! Decides from one observation what a step would do, whether it is allowed, and whether
//! it did only that.

use std::net::Ipv4Addr;

use trace_core::ipv4::{Ipv4Cidr, is_unicast};

use super::*;
use crate::change::plan::{details, eligible, state, subnet, warnings};
use crate::change::{Ipv4Settings, ServiceDetails};
use crate::inventory::{
    Adapter, AdapterKind, Ipv4Assignment, Ipv4Method, NetworkService, NicInventory,
};

/// Everything that a secondary address must leave as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Baseline {
    adapter: AdapterIdentity,
    /// Without addresses the adapter gave itself, which come and go.
    addresses: Vec<Ipv4Assignment>,
    gateway: Option<Ipv4Addr>,
    service: NetworkService,
    details: ServiceDetails,
    default_interface: Option<String>,
    name_servers: Option<Vec<String>>,
}

pub(super) fn add(
    request: &SecondaryRequest,
    now: &Observation,
) -> Result<Planned, SecondaryError> {
    let address = Ipv4Cidr::parse_host(&request.address)
        .map_err(|reason| ChangeError::InvalidAddress { reason })?;
    if let Some(target) = &request.target {
        let target = target.trim().parse();
        let target = target.map_err(|_| SecondaryError::InvalidTarget)?;
        let usable = Ipv4Cidr::new(target, address.prefix()).is_some_and(Ipv4Cidr::is_usable_host);
        if !address.contains(target) || target == address.address() || !usable {
            return Err(SecondaryError::TargetOutside);
        }
    }
    let (adapter, service) = eligible(now, &request.interface)?;
    match service.ipv4_method {
        Ipv4Method::Dhcp => {}
        Ipv4Method::Static => {
            let mut saved = service.static_ipv4.iter();
            if !saved.all(|assigned| adapter.ipv4.contains(assigned)) {
                return Err(ChangeError::SettingsNotInUse.into());
            }
        }
        // There is no address to keep, or TRACE cannot tell which one.
        Ipv4Method::Other | Ipv4Method::Unknown => {
            return Err(ChangeError::UnsupportedSettings.into());
        }
    }
    refuse_conflict(now, address)?;

    let identity = AdapterIdentity {
        interface: adapter.bsd_name.clone().ok_or(ChangeError::NoIdentity)?,
        fingerprint: adapter.fingerprint.clone().ok_or(ChangeError::NoIdentity)?,
        service_id: service.id.clone(),
    };
    let new = NewService {
        name: format!("OLKIV TRACE {}", address.address()),
        address,
    };
    planned(StepKind::Add, now, identity, new)
}

pub(super) fn remove(owned: &OwnedService, now: &Observation) -> Result<Planned, SecondaryError> {
    let ownership = ownership(&now.inventory, &now.services, owned);
    if !ownership.is_certain() {
        return Err(SecondaryError::NotOwned { ownership });
    }
    if now.remote_session == Some(true) {
        return Err(ChangeError::RemoteSession.into());
    }
    planned(
        StepKind::Remove,
        now,
        owned.adapter.clone(),
        owned.service.clone(),
    )
}

fn planned(
    kind: StepKind,
    now: &Observation,
    identity: AdapterIdentity,
    service: NewService,
) -> Result<Planned, SecondaryError> {
    let address = service.address;
    let (adapter, existing) =
        identified(&now.inventory, &identity).ok_or(ChangeError::AdapterChanged)?;
    let baseline =
        baseline(now, &identity, Some(address)).ok_or(ChangeError::UnsupportedSettings)?;
    let settings = Ipv4Settings::Static {
        address,
        router: None,
    };
    let mut warnings = warnings(now, adapter, existing, &settings);
    warnings.retain(|warning| match (kind, warning) {
        // The name servers are part of the baseline.
        (_, Warning::DnsMayChange) => false,
        (StepKind::Add, _) => true,
        (StepKind::Remove, warning) => *warning == Warning::RemoteSessionUnknown,
    });
    let step = PlannedStep {
        kind,
        service_name: existing.name.clone(),
        before: state(now, adapter, existing),
        route: Ipv4Cidr::new(address.network(), address.prefix())
            .expect("the prefix comes from a valid address"),
        default_interface: baseline.default_interface.clone(),
        name_servers: baseline.name_servers.clone(),
        adapter: identity,
        service,
        warnings,
    };
    Ok(Planned { step, baseline })
}

/// Any adapter, also this one, that has the address or reaches into the subnet.
fn refuse_conflict(now: &Observation, address: Ipv4Cidr) -> Result<(), SecondaryError> {
    let assigned = || {
        now.inventory.adapters.iter().flat_map(|adapter| {
            let name = adapter.bsd_name.clone().unwrap_or_default();
            adapter
                .ipv4
                .iter()
                .map(move |assigned| (name.clone(), assigned))
        })
    };
    if let Some((interface, _)) = assigned().find(|(_, own)| own.address == address.address()) {
        return Err(SecondaryError::AddressInUse { interface });
    }
    let subnets = assigned()
        .filter(|(_, assigned)| subnet(assigned).overlaps(address))
        .map(|(name, _)| name);
    // See `overlap` in `change::plan` for the routes that do not count.
    let routes = now.routes.iter().filter_map(|route| {
        let destination = Ipv4Cidr::new(route.destination, route.prefix)?;
        let specific = route.prefix > 1 && is_unicast(route.destination);
        (specific && destination.overlaps(address)).then(|| route.interface.clone())
    });
    match subnets.chain(routes).next() {
        Some(interface) => Err(ChangeError::SubnetOverlap { interface }.into()),
        None => Ok(()),
    }
}

/// `None` unless the hardware is the same and still has its enabled service. Unlike
/// `change::plan::identified`, other services are expected next to it.
fn identified<'a>(
    inventory: &'a NicInventory,
    identity: &AdapterIdentity,
) -> Option<(&'a Adapter, &'a NetworkService)> {
    let adapter = inventory
        .adapters
        .iter()
        .find(|adapter| is_hardware(adapter, identity))?;
    let mut services = adapter.services.iter();
    let service = services.find(|service| service.enabled && service.id == identity.service_id)?;
    Some((adapter, service))
}

fn is_hardware(adapter: &Adapter, identity: &AdapterIdentity) -> bool {
    adapter.present
        && adapter.kind == AdapterKind::Ethernet
        && adapter.bsd_name.as_ref() == Some(&identity.interface)
        && adapter.fingerprint.as_ref() == Some(&identity.fingerprint)
}

fn in_use_anywhere(inventory: &NicInventory, address: Ipv4Addr) -> bool {
    let mut adapters = inventory.adapters.iter();
    adapters.any(|adapter| adapter.ipv4.iter().any(|own| own.address == address))
}

/// Finds the recorded service by its ID and compares everything that TRACE gave it, except
/// the name.
pub(crate) fn ownership(
    inventory: &NicInventory,
    details: &[ServiceDetails],
    owned: &OwnedService,
) -> Ownership {
    let address = owned.service.address;
    let found = inventory.adapters.iter().find_map(|adapter| {
        let mut services = adapter.services.iter();
        Some((
            adapter,
            services.find(|service| service.id == owned.service_id)?,
        ))
    });
    let Some((adapter, service)) = found else {
        return match in_use_anywhere(inventory, address.address()) {
            true => Ownership::Changed,
            false => Ownership::NotFound,
        };
    };
    if adapter.bsd_name.as_ref() != Some(&owned.adapter.interface) {
        return Ownership::Changed;
    }
    if !adapter.present {
        return Ownership::AdapterMissing;
    }
    if !is_hardware(adapter, &owned.adapter) {
        return Ownership::AdapterChanged;
    }
    let assigned = Ipv4Assignment {
        address: address.address(),
        prefix: Some(address.prefix()),
    };
    let plain = details
        .iter()
        .any(|details| details.service_id == service.id && details.unsupported.is_empty());
    if service.ipv4_method != Ipv4Method::Static
        || service.static_ipv4 != [assigned]
        || service.static_router.is_some()
        || !plain
    {
        return Ownership::Changed;
    }
    match adapter.ipv4.contains(&assigned) {
        true => Ownership::InUse,
        false => Ownership::NotInUse,
    }
}

/// `except` is the secondary address itself.
fn baseline(
    now: &Observation,
    identity: &AdapterIdentity,
    except: Option<Ipv4Cidr>,
) -> Option<Baseline> {
    let (adapter, service) = identified(&now.inventory, identity)?;
    let except = except.map(Ipv4Cidr::address);
    let mut defaults = now.inventory.adapters.iter();
    Some(Baseline {
        adapter: identity.clone(),
        addresses: adapter
            .ipv4
            .iter()
            .filter(|own| !own.address.is_link_local() && Some(own.address) != except)
            .copied()
            .collect(),
        // Without any router, macOS may name an address of the adapter itself.
        gateway: adapter
            .gateway
            .filter(|gateway| adapter.ipv4.iter().all(|own| own.address != *gateway)),
        service: service.clone(),
        details: details(now, service)?.clone(),
        default_interface: defaults
            .find(|adapter| adapter.default_route)
            .and_then(|adapter| adapter.bsd_name.clone()),
        name_servers: now.name_servers.clone(),
    })
}

/// Whether nothing that was there is gone or different. What arrives on its own, such as a
/// first DHCP lease, is no harm. `None` when the adapter is gone.
fn kept(before: &Baseline, now: &Observation, except: Ipv4Cidr) -> Option<bool> {
    let hardware = |adapter| is_hardware(adapter, &before.adapter);
    if !now.inventory.adapters.iter().any(hardware) {
        return None;
    }
    let Some(after) = baseline(now, &before.adapter, Some(except)) else {
        return Some(false);
    };
    let same_details = ServiceDetails {
        dhcp_lease: None,
        ..before.details.clone()
    } == ServiceDetails {
        dhcp_lease: None,
        ..after.details.clone()
    };
    Some(
        before
            .addresses
            .iter()
            .all(|own| after.addresses.contains(own))
            && (before.gateway.is_none() || before.gateway == after.gateway)
            && before.service == after.service
            && same_details
            && (before.details.dhcp_lease != Some(true) || after.details.dhcp_lease == Some(true))
            && before.default_interface == after.default_interface
            && (before.name_servers.is_none() || before.name_servers == after.name_servers),
    )
}

/// Whether the adapter has the address and everything it had before.
pub(super) fn added(
    now: &Observation,
    owned: &OwnedService,
    before: &Baseline,
) -> Result<(), Failure> {
    match ownership(&now.inventory, &now.services, owned) {
        Ownership::InUse => intact(now, owned, before),
        Ownership::NotInUse => Err(Failure::NotInUse),
        Ownership::NotFound => Err(Failure::NotSaved),
        Ownership::AdapterMissing | Ownership::AdapterChanged => Err(Failure::AdapterLost),
        Ownership::Changed | Ownership::Unknown => Err(Failure::ChangedElsewhere),
    }
}

/// Whether the service and its address are gone and everything else is there.
pub(super) fn removed(
    now: &Observation,
    owned: &OwnedService,
    before: &Baseline,
) -> Result<(), Failure> {
    let mut services = now.inventory.adapters.iter().flat_map(|a| &a.services);
    if services.any(|service| service.id == owned.service_id) {
        let mut adapters = now.inventory.adapters.iter();
        return match adapters.any(|adapter| is_hardware(adapter, &owned.adapter)) {
            true => Err(Failure::NotSaved),
            false => Err(Failure::AdapterLost),
        };
    }
    if in_use_anywhere(&now.inventory, owned.service.address.address()) {
        return Err(Failure::NotInUse);
    }
    intact(now, owned, before)
}

fn intact(now: &Observation, owned: &OwnedService, before: &Baseline) -> Result<(), Failure> {
    match kept(before, now, owned.service.address) {
        Some(true) => Ok(()),
        Some(false) => Err(Failure::OriginalAffected),
        None => Err(Failure::AdapterLost),
    }
}

pub(super) fn observed(now: &Observation, identity: &AdapterIdentity) -> Option<ObservedIpv4> {
    let (adapter, service) = identified(&now.inventory, identity)?;
    Some(state(now, adapter, service))
}
