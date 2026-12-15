//! Decides from one observation what a change would do and whether it is allowed.

use trace_core::ipv4::{Ipv4Cidr, is_unicast};

use super::*;
use crate::inventory::{Adapter, Ipv4Method, NetworkService};

/// The state of an adapter compared with some settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Check {
    /// Not there, or not certainly the same hardware and service.
    Gone,
    Different,
    /// The settings are saved, but not in use.
    Saved,
    InUse,
}

pub(super) fn change(
    request: &ChangeRequest,
    now: &Observation,
) -> Result<PlannedChange, ChangeError> {
    let desired = desired(&request.settings)?;
    let (adapter, service) = eligible(now, &request.interface)?;
    let planned = planned(ChangeKind::Change, now, adapter, service, desired)?;

    if service.static_ipv4.len() > 1 || adapter.ipv4.len() > 1 {
        return Err(ChangeError::SeveralAddresses);
    }
    let original = planned.before.settings.as_ref();
    let original = original.ok_or(ChangeError::UnsupportedSettings)?;
    if matches!(original, Ipv4Settings::Static { .. }) && !in_use(&planned.before, original) {
        return Err(ChangeError::SettingsNotInUse);
    }
    let same = match (original, &planned.desired) {
        // A request has no client ID, so a change could only lose one.
        (Ipv4Settings::Dhcp { .. }, Ipv4Settings::Dhcp { .. }) => true,
        (original, desired) => original == desired,
    };
    if same {
        return Err(ChangeError::NoChange);
    }
    if let Some(interface) = overlap(now, adapter, &planned.desired) {
        return Err(ChangeError::SubnetOverlap { interface });
    }
    Ok(planned)
}

/// Unlike a change, accepts any present settings, because they are what went wrong.
pub(super) fn recovery(
    record: &ChangeRecord,
    now: &Observation,
) -> Result<PlannedChange, ChangeError> {
    let (adapter, service) = eligible(now, &record.adapter.interface)?;
    let original = record.original.clone();
    let mut planned = planned(ChangeKind::Recovery, now, adapter, service, original)?;
    if planned.adapter != record.adapter {
        return Err(ChangeError::AdapterChanged);
    }
    // The write would drop what it cannot express, and the record does not have it.
    if details(now, service).is_none_or(|details| !details.unsupported.is_empty()) {
        return Err(ChangeError::UnsupportedSettings);
    }
    if check(now, &record.adapter, &record.original) == Check::InUse {
        return Err(ChangeError::NoChange);
    }
    if let Some(interface) = overlap(now, adapter, &planned.desired) {
        planned.warnings.push(Warning::SubnetOverlap { interface });
    }
    Ok(planned)
}

pub(super) fn check(
    now: &Observation,
    identity: &AdapterIdentity,
    settings: &Ipv4Settings,
) -> Check {
    match observed(now, identity) {
        None => Check::Gone,
        Some(state) if state.settings.as_ref() != Some(settings) => Check::Different,
        Some(state) if in_use(&state, settings) => Check::InUse,
        Some(_) => Check::Saved,
    }
}

/// `None` unless the adapter is certainly the one of `identity`.
pub(super) fn observed(now: &Observation, identity: &AdapterIdentity) -> Option<ObservedIpv4> {
    let (adapter, service) = identified(&now.inventory, identity)?;
    Some(state(now, adapter, service))
}

/// `None` unless this is certainly the same Ethernet hardware with only this service.
pub(crate) fn identified<'a>(
    inventory: &'a NicInventory,
    identity: &AdapterIdentity,
) -> Option<(&'a Adapter, &'a NetworkService)> {
    let adapter = present(inventory, &identity.interface)?;
    if adapter.kind != AdapterKind::Ethernet
        || adapter.fingerprint.as_ref() != Some(&identity.fingerprint)
    {
        return None;
    }
    let mut enabled = adapter.services.iter().filter(|service| service.enabled);
    let service = enabled.next().filter(|_| enabled.next().is_none())?;
    (service.id == identity.service_id).then_some((adapter, service))
}

fn desired(requested: &RequestedSettings) -> Result<Ipv4Settings, ChangeError> {
    let RequestedSettings::Static { address, router } = requested else {
        return Ok(Ipv4Settings::Dhcp { client_id: None });
    };
    let address =
        Ipv4Cidr::parse_host(address).map_err(|reason| ChangeError::InvalidAddress { reason })?;
    let router = router
        .as_ref()
        .map(|router| router.trim().parse())
        .transpose()
        .map_err(|_| ChangeError::InvalidRouter)?;
    let settings = Ipv4Settings::Static { address, router };
    match settings.is_valid() {
        true => Ok(settings),
        false => Err(ChangeError::InvalidRouter),
    }
}

fn present<'a>(inventory: &'a NicInventory, interface: &str) -> Option<&'a Adapter> {
    let mut adapters = inventory.adapters.iter();
    adapters.find(|adapter| adapter.present && adapter.bsd_name.as_deref() == Some(interface))
}

/// One physical Ethernet adapter with a link and one enabled service.
pub(crate) fn eligible<'a>(
    now: &'a Observation,
    interface: &str,
) -> Result<(&'a Adapter, &'a NetworkService), ChangeError> {
    let adapter = present(&now.inventory, interface).ok_or(ChangeError::AdapterNotFound)?;
    if adapter.kind != AdapterKind::Ethernet {
        return Err(ChangeError::NotEthernet { kind: adapter.kind });
    }
    if adapter.link != LinkState::Up {
        return Err(ChangeError::LinkNotUp { link: adapter.link });
    }
    if now.remote_session == Some(true) {
        return Err(ChangeError::RemoteSession);
    }
    let enabled: Vec<_> = adapter
        .services
        .iter()
        .filter(|service| service.enabled)
        .collect();
    match enabled[..] {
        [service] => Ok((adapter, service)),
        _ => Err(ChangeError::AmbiguousService {
            enabled: enabled.len(),
        }),
    }
}

fn planned(
    kind: ChangeKind,
    now: &Observation,
    adapter: &Adapter,
    service: &NetworkService,
    desired: Ipv4Settings,
) -> Result<PlannedChange, ChangeError> {
    let before = state(now, adapter, service);
    Ok(PlannedChange {
        kind,
        adapter: AdapterIdentity {
            interface: adapter.bsd_name.clone().ok_or(ChangeError::NoIdentity)?,
            fingerprint: adapter.fingerprint.clone().ok_or(ChangeError::NoIdentity)?,
            service_id: service.id.clone(),
        },
        service_name: service.name.clone(),
        default_route: default_route_effect(&before, &desired),
        warnings: warnings(now, adapter, service, &desired),
        before,
        desired,
    })
}

pub(crate) fn details<'a>(
    now: &'a Observation,
    service: &NetworkService,
) -> Option<&'a ServiceDetails> {
    let mut services = now.services.iter();
    services.find(|details| details.service_id == service.id)
}

pub(crate) fn state(
    now: &Observation,
    adapter: &Adapter,
    service: &NetworkService,
) -> ObservedIpv4 {
    let details = details(now, service);
    ObservedIpv4 {
        settings: details.and_then(|details| settings(service, details)),
        addresses: adapter.ipv4.clone(),
        gateway: adapter.gateway,
        default_route: adapter.default_route,
        dhcp_lease: details.and_then(|details| details.dhcp_lease),
    }
}

/// `None` for everything that could not be written back exactly.
fn settings(service: &NetworkService, details: &ServiceDetails) -> Option<Ipv4Settings> {
    if !details.unsupported.is_empty() {
        return None;
    }
    let settings = match (service.ipv4_method, &service.static_ipv4[..]) {
        (Ipv4Method::Dhcp, _) => Ipv4Settings::Dhcp {
            client_id: details.dhcp_client_id.clone(),
        },
        (Ipv4Method::Static, [assigned]) => Ipv4Settings::Static {
            address: Ipv4Cidr::new(assigned.address, assigned.prefix?)?,
            router: service.static_router,
        },
        _ => return None,
    };
    Some(settings).filter(Ipv4Settings::is_valid)
}

fn in_use(state: &ObservedIpv4, settings: &Ipv4Settings) -> bool {
    match *settings {
        Ipv4Settings::Dhcp { .. } => {
            let routable = |assigned: &Ipv4Assignment| !assigned.address.is_link_local();
            // The address alone could still be the static one from before.
            state.dhcp_lease == Some(true) && state.addresses.iter().any(routable)
        }
        Ipv4Settings::Static { address, router } => {
            let assigned = Ipv4Assignment {
                address: address.address(),
                prefix: Some(address.prefix()),
            };
            // Without a router, macOS may name the adapter's own address.
            let gateway = match router {
                Some(_) => state.gateway == router,
                None => state.gateway.is_none_or(|own| own == address.address()),
            };
            state.addresses == [assigned] && gateway
        }
    }
}

fn default_route_effect(
    before: &ObservedIpv4,
    desired: &Ipv4Settings,
) -> Option<DefaultRouteEffect> {
    let has = before.default_route || before.gateway.is_some();
    let gets = match desired {
        // The server decides.
        Ipv4Settings::Dhcp { .. } => true,
        Ipv4Settings::Static { router, .. } => router.is_some(),
    };
    match (has, gets) {
        (true, true) => Some(DefaultRouteEffect::MayChange),
        (true, false) => Some(DefaultRouteEffect::MayBeRemoved),
        (false, true) => Some(DefaultRouteEffect::MayBeAdded),
        (false, false) => None,
    }
}

pub(crate) fn warnings(
    now: &Observation,
    adapter: &Adapter,
    service: &NetworkService,
    desired: &Ipv4Settings,
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    if service.ipv4_method == Ipv4Method::Dhcp || matches!(desired, Ipv4Settings::Dhcp { .. }) {
        warnings.push(Warning::DnsMayChange);
    }
    if let Ipv4Settings::Static { address, .. } = desired {
        if !address.address().is_private() {
            warnings.push(Warning::PublicAddress);
        }
        for other in &now.inventory.adapters {
            // Addresses in use refuse the change instead, see `overlap`.
            if std::ptr::eq(other, adapter) {
                continue;
            }
            for saved in other.services.iter().filter(|service| service.enabled) {
                if saved
                    .static_ipv4
                    .iter()
                    .any(|assigned| subnet(assigned).overlaps(*address))
                {
                    warnings.push(Warning::SavedSubnetOverlap {
                        service: saved.name.clone().unwrap_or_else(|| saved.id.clone()),
                    });
                }
            }
        }
    }
    if now.remote_session.is_none() {
        warnings.push(Warning::RemoteSessionUnknown);
    }
    warnings
}

/// Another interface that has an address in, or a route into, the desired subnet. With a
/// VPN, the route often is the only sign. The subnet of a DHCP lease is not known yet.
fn overlap(now: &Observation, adapter: &Adapter, desired: &Ipv4Settings) -> Option<String> {
    let Ipv4Settings::Static { address, .. } = *desired else {
        return None;
    };
    let own = adapter.bsd_name.as_deref();
    let others = now.inventory.adapters.iter().filter_map(|other| {
        let name = other
            .bsd_name
            .as_deref()
            .filter(|name| Some(*name) != own)?;
        let mut subnets = other.ipv4.iter().map(subnet);
        subnets
            .any(|subnet| subnet.overlaps(address))
            .then_some(name)
    });
    let routes = now.routes.iter().filter_map(|route| {
        let name = Some(route.interface.as_str()).filter(|name| Some(*name) != own)?;
        // A default route, also one split in halves as VPNs do, covers every subnet and
        // gives way to the one of the adapter. Multicast is no subnet at all.
        let specific = route.prefix > 1 && is_unicast(route.destination);
        let destination = Ipv4Cidr::new(route.destination, route.prefix)?;
        (specific && destination.overlaps(address)).then_some(name)
    });
    others.chain(routes).next().map(str::to_owned)
}

/// Just the address when the prefix is unknown.
pub(crate) fn subnet(assigned: &Ipv4Assignment) -> Ipv4Cidr {
    assigned
        .prefix
        .and_then(|prefix| Ipv4Cidr::new(assigned.address, prefix))
        .or_else(|| Ipv4Cidr::new(assigned.address, 32))
        .expect("32 is a valid prefix")
}
