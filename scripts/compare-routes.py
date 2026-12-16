#!/usr/bin/env python3
"""Compare `trace-cli routes`, `route` and `neighbors` with netstat, route and arp.

Reads only, and sends nothing. Exits 1 on any difference. The tables change while the Mac
is in use, so a comparison counts only when trace-cli read the same before and after the
macOS tool. Values are compared in full; the printed text hides the last three parts of
each address that belongs to this site, and the device half of each MAC address.
"""
import json
import re
import subprocess
import sys
from collections import Counter

CLI = sys.argv[1]
PUBLIC = {"0.0.0.0", "127.0.0.0", "127.0.0.1", "192.0.2.1", "255.255.255.255", "224.0.0.0"}


def run(*args):
    return subprocess.run(args, capture_output=True, text=True, check=True).stdout


def ours(*args):
    return json.loads(run(CLI, *args))


def steady(read, tool):
    """Our value and the one of the tool, from a moment in which nothing changed."""
    for _ in range(20):
        before, theirs, after = read(), tool(), read()
        if before == after:
            return before, theirs
    sys.exit("the tables never stood still")


def hide(text):
    text = re.sub(
        r"\b(\d+)\.\d+\.\d+\.\d+\b", lambda m: m[0] if m[0] in PUBLIC else f"{m[1]}.x.x.x", text
    )
    return re.sub(r"((?:[0-9a-f]{2}:){3})(?:[0-9a-f]{2}:){2}[0-9a-f]{2}", r"\1xx:xx:xx", text)


failures = 0


def check(label, mine, theirs):
    global failures
    same = mine == theirs
    failures += not same
    text = f"{'ok  ' if same else 'DIFF'} {label}: {mine!r}" + ("" if same else f" != {theirs!r}")
    print(hide(text))


def check_rows(label, mine, theirs, quiet=lambda row: False):
    """Prints only the number of the quiet rows."""
    extra, missing = Counter(mine) - Counter(theirs), Counter(theirs) - Counter(mine)
    for row in mine:
        if not quiet(row):
            print(hide(f"     {row}"))
    if silent := sum(map(quiet, mine)):
        print(f"     and {silent} copies for one address each, which would name visited hosts")
    for name, rows in (("only in trace-cli", extra), ("only in the tool", missing)):
        for row in rows.elements():
            print(hide(f"     {name}: {row}"))
    check(f"{label}, {len(mine)} rows and {len(theirs)} from the tool", not (extra or missing), True)


def destination(text):
    """netstat leaves out trailing zero parts, and the prefix when it is 8, 16 or 24."""
    if text == "default":
        return "0.0.0.0", 0
    address, _, prefix = text.partition("/")
    parts = address.split(".")
    full = ".".join(parts + ["0"] * (4 - len(parts)))
    return full, int(prefix) if prefix else 8 * len(parts)


def netstat(options):
    rows = []
    for line in run("/usr/sbin/netstat", options, "-f", "inet").splitlines():
        fields = line.split()
        if len(fields) < 4 or fields[0] == "Destination" or "U" not in fields[2]:
            continue
        to, gateway, flags, interface = fields[:4]
        # A small b marks a broadcast address, and W a copy for one address.
        if "R" in flags or "B" in flags:
            hop = "BLOCKED"
        elif "G" in flags:
            hop = gateway if re.fullmatch(r"\d+(\.\d+){3}", gateway) else "unknown"
        else:
            hop = "DIRECT"
        rows.append((*destination(to), hop, interface, "I" in flags, "W" in flags))
    return rows


def hop(route):
    next_hop = route["nextHop"]
    return next_hop.get("address", next_hop["kind"]) or "unknown"


def routes():
    keys = ("interface", "scoped", "cloned")
    return [
        (r["destination"], r["prefix"], hop(r), *(r[key] for key in keys))
        for r in ours("routes", "--json")
    ]


print("== netstat -arn -f inet")
table, theirs = steady(routes, lambda: netstat("-arn"))
check_rows("routes", table, theirs, quiet=lambda row: row[5])

print("\n== netstat -rn -f inet")
# Without -a, netstat leaves out the copies of routes that lead to a gateway.
shown = lambda: [row for row in routes() if not (row[5] and row[2] != "DIRECT")]
check_rows("routes", *steady(shown, lambda: netstat("-rn")), quiet=lambda row: row[5])


def arp():
    rows = []
    for line in run("/usr/sbin/arp", "-an").splitlines():
        found = re.match(r"\S+ \(([\d.]+)\) at (\S+) on (\S+)(.*)", line)
        mac = None if found[2] == "(incomplete)" else found[2]
        mac = mac and ":".join(part.zfill(2) for part in mac.split(":"))
        rows.append((found[1], mac, found[3], mac is not None and "permanent" in found[4]))
    return rows


def neighbors():
    return [
        (n["address"], n["mac"], n["interface"], n["state"] == "PERMANENT")
        for n in ours("neighbors", "--json")
    ]


print("\n== arp -an")
check_rows("neighbours", *steady(neighbors, arp))


def route_get(target):
    """`-v` also prints the addresses of the answer. The last one is the source address.

    Without `-host`, the tool takes an address such as 224.0.0.0 for a whole network.
    """
    text = run("/sbin/route", "-nv", "get", "-host", target)
    field = lambda name: (re.search(rf"^ *{name}: (\S+)$", text, re.M) or [None, None])[1]
    flags = re.findall(r"flags: ?<(.*)>", text)[-1].split(",")
    names = re.findall(r"sockaddrs: <(.*)>", text)[-1].split(",")
    assert names[-1] == "IFA", names
    source = text.rstrip().splitlines()[-1].split()[-1]
    to = field("destination")
    if "REJECT" in flags or "BLACKHOLE" in flags:
        next_hop = "BLOCKED"
    else:
        next_hop = field("gateway") if "GATEWAY" in flags else "DIRECT"
    return ("0.0.0.0" if to == "default" else to, next_hop, field("interface"), source)


def lookup(target):
    answer = ours("route", target)
    route = answer["route"]
    return (route["destination"], hop(route), route["interface"], answer["source"])


print("\n== route -n get -host (destination, next hop, interface, source)")
adapters = ours("nics", "--json")["adapters"]
targets = ["127.0.0.1", "192.0.2.1", "224.0.0.251", "255.255.255.255"]
targets += [a["gateway"] for a in adapters if a["gateway"]]
targets += [i["address"] for a in adapters for i in a["ipv4"]]
targets += [n[0] for n in neighbors()]
# The first address of every network of the table.
targets += [r[0] for r in table if r[0] != "0.0.0.0" and not r[5]]
for target in dict.fromkeys(targets):
    check(target, *steady(lambda: lookup(target), lambda: route_get(target)))

copies = [r[0] for r in table if r[5]]
pairs = [steady(lambda: lookup(t), lambda: route_get(t)) for t in dict.fromkeys(copies)]
check(f"{len(pairs)} addresses with a copy, not named here", all(a == b for a, b in pairs), True)

print(f"\n{'ALL AGREE' if not failures else f'{failures} DIFFERENCES'}")
sys.exit(bool(failures))
