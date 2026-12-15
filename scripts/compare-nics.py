#!/usr/bin/env python3
"""Compare `trace-cli nics --json` with ifconfig, networksetup and netstat.

Reads only. Exits 1 on any difference. Values are compared in full; the device half
of each MAC address is hidden in the printed text.
"""
import json
import re
import subprocess
import sys


def run(*args):
    return subprocess.run(args, capture_output=True, text=True, check=True).stdout


def normal_mac(text):
    parts = (text or "").split(":")
    return ":".join(p.zfill(2) for p in parts).lower() if len(parts) == 6 else None


def mask(prefix):
    bits = (0xFFFFFFFF << (32 - prefix)) & 0xFFFFFFFF
    return ".".join(str(bits >> shift & 255) for shift in (24, 16, 8, 0))


failures = 0


def check(label, ours, theirs):
    global failures
    same = ours == theirs
    failures += not same
    text = f"{'ok  ' if same else 'DIFF'} {label}: {ours!r}" + ("" if same else f" != {theirs!r}")
    print(re.sub(r"((?:[0-9a-f]{2}:){3})(?:[0-9a-f]{2}:){2}[0-9a-f]{2}", r"\1xx:xx:xx", text))


adapters = json.loads(run(sys.argv[1], "nics", "--json"))["adapters"]
present = {a["bsdName"]: a for a in adapters if a["present"]}

print("== ifconfig")
blocks = dict(re.findall(r"^(\S+): (flags.*(?:\n\s.*)*)", run("/sbin/ifconfig", "-a"), re.M))
check("interfaces", sorted(present), sorted(blocks))
for name in sorted(blocks):
    block, adapter = blocks[name], present.get(name)
    if not adapter:
        continue
    inet = re.findall(r"^\s+inet (\S+)(?: --> \S+)? netmask 0x([0-9a-f]{8})", block, re.M)
    ether = re.search(r"^\s+ether (\S+)", block, re.M)
    status = re.search(r"^\s+status: (.+)", block, re.M)
    check(f"{name} mac", adapter["mac"], ether and ether[1])
    check(
        f"{name} ipv4",
        [(i["address"], mask(i["prefix"])) for i in adapter["ipv4"]],
        [(a, ".".join(str(b) for b in bytes.fromhex(m))) for a, m in inet],
    )
    expected = {"active": "UP", "inactive": "DOWN"}.get(status and status[1], "UNKNOWN")
    check(f"{name} link", adapter["link"], expected)

print("== networksetup")
services = [(s, a) for a in adapters for s in a["services"]]
listed = run("/usr/sbin/networksetup", "-listallnetworkservices").splitlines()[1:]
devices = run("/usr/sbin/networksetup", "-listnetworkserviceorder")
devices = re.findall(r"^\((?:\d+|\*)\) (.*)\n\(Hardware Port: .*, Device: (.*)\)$", devices, re.M)
devices = dict(devices)
for line in listed:
    name, enabled = line.removeprefix("*"), not line.startswith("*")
    found = [(s, a) for s, a in services if s["name"] == name]
    check(f"[{name}] services found", len(found), 1)
    if len(found) != 1:
        continue
    service, adapter = found[0]
    check(f"[{name}] enabled", service["enabled"], enabled)
    if devices[name]:
        check(f"[{name}] interface", adapter["bsdName"], devices[name])
    else:
        check(f"[{name}] kind without a device", adapter["kind"], "VPN")

    info = run("/usr/sbin/networksetup", "-getinfo", name)
    field = lambda key: (re.search(rf"^{key}: (?!\(null\))(.+)$", info, re.M) or [None, None])[1]
    method = re.match(r"(DHCP|Manual) Configuration", info)
    method = {"DHCP": "DHCP", "Manual": "STATIC"}[method[1]] if method else "OTHER"
    check(f"[{name}] method", service["ipv4Method"], method)
    if method != "OTHER":
        static = method == "STATIC"
        ipv4 = service["staticIpv4"] if static else adapter["ipv4"]
        router = service["staticRouter"] if static else adapter["gateway"]
        # getinfo prints nothing live for an unplugged adapter, and neither do we.
        check(f"[{name}] address", ipv4[0]["address"] if ipv4 else None, field("IP address"))
        check(f"[{name}] mask", mask(ipv4[0]["prefix"]) if ipv4 else None, field("Subnet mask"))
        check(f"[{name}] router", router, field("Router"))
    hardware = field("Ethernet Address") or field("Wi-Fi ID")
    # getinfo has no address line for bridges.
    if re.search(r"^(Ethernet Address|Wi-Fi ID):", info, re.M):
        check(f"[{name}] hardware mac", adapter["hardwareMac"], normal_mac(hardware))

hidden = sorted(s["name"] for s, _ in services if s["name"] not in [n.lstrip("*") for n in listed])
print("not listed by networksetup:", hidden)

print("== netstat")
# The flag I marks a route that applies only to sockets already bound to the interface.
routes = [r.split() for r in run("/usr/sbin/netstat", "-rn", "-f", "inet").splitlines()]
default = [r[3] for r in routes if r and r[0] == "default" and "I" not in r[2]]
check("default route", [n for n, a in present.items() if a["defaultRoute"]], default)

print(f"\n{'ALL AGREE' if not failures else f'{failures} DIFFERENCES'}")
sys.exit(bool(failures))
