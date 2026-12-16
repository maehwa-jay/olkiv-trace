#!/usr/bin/env python3
"""Compare `trace-cli dns` with `scutil --dns`.

Reads only, and asks no server. Exits 1 on any difference. The settings can change while
the Mac is in use, so a comparison counts only when trace-cli read the same before and after
the macOS tool. Values are compared in full; the printed text hides most of each address.
"""
import json
import re
import subprocess
import sys

CLI = sys.argv[1]


def run(*args):
    return subprocess.run(args, capture_output=True, text=True, check=True).stdout


def ours():
    return json.loads(run(CLI, "dns", "--json"))


def resolvers(section):
    """Each resolver as its servers, its interface and whether it is for some names only."""
    found = []
    for text in re.split(r"^resolver #\d+$", section, flags=re.M)[1:]:
        interface = re.search(r"if_index : \d+ \((\S+)\)", text)
        found.append(
            (
                re.findall(r"nameserver\[\d+\] : (\S+)", text),
                interface and interface[1],
                re.search(r"^ *domain +:", text, re.M) is not None,
            )
        )
    return found


for _ in range(20):
    before, text, after = ours(), run("/usr/sbin/scutil", "--dns"), ours()
    if before == after:
        break
else:
    sys.exit("the settings never stood still")

general, scoped = text.split("DNS configuration (for scoped queries)")
failures = 0


def hide(servers):
    return [re.sub(r"^([0-9a-f]+[.:]).*", r"\1…", server) for server in servers]


def check(label, mine, theirs):
    global failures
    same = mine == theirs
    failures += not same
    print(f"{'ok  ' if same else 'DIFF'} {label}: {hide(mine)}" + ("" if same else f" != {hide(theirs)}"))


first = next((servers for servers, _, limited in resolvers(general) if not limited), [])
check("for names in general", before["general"], first)

# scutil lists only interfaces with a server.
mine = {}
for entry in before["interfaces"]:
    if entry["servers"]:
        mine.setdefault(entry["interface"], []).extend(entry["servers"])
theirs = {interface: servers for servers, interface, _ in resolvers(scoped) if servers}
for interface in sorted(mine.keys() | theirs.keys()):
    check(interface, mine.get(interface, []), theirs.get(interface, []))

print("ALL AGREE" if not failures else f"{failures} DIFFERENCES")
sys.exit(bool(failures))
