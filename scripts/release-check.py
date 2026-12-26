#!/usr/bin/env python3
"""Check the release bundle and launch it the way Finder does, or take pictures of the window.

  launch    the bundle: arm64, signature, contents; `open`, "ui ready" in its log, clean quit.
            First with the default settings: no network socket in the app or its WebKit
            processes until the first update check is due, then only to trace.olkivlabs.io
            on 443. Then with automatic checks turned off: no network socket at all
  pictures  the page as WebKit draws it, in a window of 1440x900 and 1280x800. Needs a build with the check control
            of src-tauri/src/loopback_check.rs, which the release bundle does not have

Build first: npx --no-install tauri build --bundles app -- --locked

The app runs with a temporary HOME. Apart from 127.0.0.1, the only request is the update
check of the first launch to trace.olkivlabs.io. Changes nothing. Stops everything it
starts. Exits 1 on any difference.
"""

import argparse
import base64
import importlib.util
import json
import os
import plistlib
import re
import shutil
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("stability", ROOT / "scripts/stability-check.py")
stability = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stability)
loopback = stability.loopback
check, wait_for, d1 = loopback.check, loopback.wait_for, loopback.d1

BUNDLE = ROOT / "target/release/bundle/macos/OLKIV TRACE.app"
# src/lib/update.ts FIRST_CHECK_MS, counted from "ui ready", with a margin.
FIRST_CHECK_S = 4.5
UPDATE_HOST = "trace.olkivlabs.io"
DATA = "Library/Application Support/com.olkivlabs.trace"
# The same request as "Quit" in the Dock.
QUIT = (
    "ObjC.import('AppKit');"
    "$.NSRunningApplication.runningApplicationWithProcessIdentifier({pid}).terminate"
)


def output(*command):
    return subprocess.run(command, capture_output=True, text=True)


def check_bundle(bundle):
    info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    binary = bundle / "Contents/MacOS" / info["CFBundleExecutable"]
    kind = output("file", "-b", str(binary)).stdout.strip()
    check(kind == "Mach-O 64-bit executable arm64", kind)
    print(f"     {info['CFBundleIdentifier']} {info['CFBundleShortVersionString']}, "
          f"macOS {info['LSMinimumSystemVersion']} or later")
    signed = output("codesign", "--verify", "--deep", "--strict", str(bundle))
    check(signed.returncode == 0, f"the signature covers the bundle {signed.stderr.strip()}")
    check("NSLocalNetworkUsageDescription" in info, "it says what the local network is used for")

    data = binary.read_bytes()
    # The compiler turns names of 8 bytes into numbers: app_info and diagnose.
    commands = re.findall(r'^    "(\w{9,})",$', (ROOT / "src-tauri/build.rs").read_text(), re.M)
    missing = [name for name in commands if name.encode() not in data]
    check(commands and not missing, f"all {len(commands)} long command names are in it {missing or ''}")
    names = (b"OLKIV_TRACE_LOOPBACK_CHECK", b"traceCheck", b"OLKIV_TRACE_UPDATE_ENDPOINT",
             b"OLKIV_TRACE_UPDATE_PUBKEY")
    hooks = [name for name in names if name in data]
    check(not hooks, "the control for tests and the update overrides for tests are not in it")
    check(b"https://trace.olkivlabs.io/updates/latest.json" in data,
          "it asks trace.olkivlabs.io for updates")
    linked = output("otool", "-L", str(binary)).stdout.splitlines()[1:]
    foreign = [line for line in linked if not line.strip().startswith(("/System/", "/usr/lib/"))]
    check(not foreign, f"it needs only libraries of macOS {foreign or ''}")


def running():
    """The processes of the app. Their path is not compared, macOS decomposes its Hangul."""
    return {int(pid) for pid in output("pgrep", "-x", "olkiv-trace").stdout.split()}


def sockets(pids):
    command = ["lsof", "-nP", "-a", "-p", ",".join(map(str, pids)), "-i"]
    return output(*command).stdout.splitlines()[1:]


def check_method():
    """lsof has to see a connection for its silence to mean something."""
    with socket.create_server((loopback.LOOPBACK, 0)) as server:
        with socket.create_connection(server.getsockname()):
            seen = [line for line in sockets([os.getpid()]) if "->" in line]
    check(seen, "lsof shows a connection of this script, so it would show one of the app")


def remote(line):
    """The far end of an lsof line, as (address, port), or None for a socket without one."""
    if "->" not in line:
        return None
    far = line.split("->", 1)[1].split()[0]
    address, port = far.rsplit(":", 1)
    return address.strip("[]"), port


def launch(bundle, log, seconds, home, allowed):
    """`allowed` are the far ends that are fine once the first update check is due."""
    apps, web = running(), stability.web_processes()
    # `open` passes its environment on to the app.
    environment = {**os.environ, "HOME": str(home), "CFFIXED_USER_HOME": str(home)}
    opened = subprocess.run(["open", "-n", "--stderr", str(log), str(bundle)],
                            capture_output=True, text=True, env=environment)
    check(opened.returncode == 0, f"open -n {bundle.name!r} {opened.stderr.strip()}")
    begun = time.monotonic()
    [pid] = wait_for("the process", lambda: running() - apps)
    try:
        wait_for("the UI", lambda: log.exists() and "[trace] ui ready" in log.read_text())
        ready = time.monotonic()
        print(f"ok   its log says that the UI is ready, {ready - begun:.1f} s after open")
        # Helpers of other programs that start meanwhile are watched too, which is stricter.
        helpers = stability.web_processes() - web
        check(len(helpers) >= 3, f"PID {pid}, its WebKit processes {sorted(helpers)}")
        early, late, other, samples, begun = set(), set(), set(), 0, time.monotonic()
        while time.monotonic() - begun < seconds:
            due = time.monotonic() - ready >= FIRST_CHECK_S
            for line in sockets([pid, *helpers]):
                if not due:
                    early.add(line)
                elif (remote(line) or (None, None)) in allowed:
                    late.add(line)
                else:
                    other.add(line)
            samples += 1
            time.sleep(0.1)
        check(pid in running(), "it still runs")
        check(not early, f"no network socket before the first update check is due {early or ''}")
        check(not other, f"no other socket in {samples} samples of lsof over {seconds} s {other or ''}")
        if allowed:
            print(f"     {len(late)} lines of lsof for the update check {sorted(late)[:2]}")
        output("osascript", "-l", "JavaScript", "-e", QUIT.format(pid=pid))
        wait_for("the end of the process", lambda: pid not in running())
        wait_for("the end of WebKit", lambda: not helpers & stability.web_processes())
    finally:
        if pid in running():
            os.kill(pid, 15)
    lines = log.read_text().splitlines()
    check(lines[-1] == "[trace] stopped", f"it quit cleanly, its whole log: {lines}")


def take(app, out, name):
    time.sleep(1)
    tiff = out / f"{name}.tiff"
    tiff.write_bytes(base64.b64decode(app.ask("picture")))
    check(tiff.stat().st_size > 0, f"picture {name}")
    subprocess.run(["sips", "-s", "format", "png", tiff, "--out", out / f"{name}.png"],
                   check=True, stdout=subprocess.DEVNULL)
    tiff.unlink()


def pictures(binary, out):
    out.mkdir(parents=True, exist_ok=True)
    home = Path(tempfile.mkdtemp(prefix="olkiv-trace-home-"))
    os.environ.update(HOME=str(home), CFFIXED_USER_HOME=str(home))
    port = loopback.free_port()
    app = stability.start_app(binary)
    done = threading.Event()
    senders = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(2)]

    def send(sender, camera, rate):
        number, begun = 0, time.monotonic()
        while not done.is_set():
            body = bytearray(loopback.ADDENDUM[0][:28])
            body[1] = camera
            sender.sendto(bytes(body) + bytes([(0x40 - sum(body)) % 256]), (loopback.LOOPBACK, port))
            number += 1
            time.sleep(max(0.0, begun + number / rate - time.monotonic()))

    threads = [threading.Thread(target=send, args=(sender, camera, rate))
               for sender, camera, rate in zip(senders, (7, 8), (60, 30))]
    try:
        take(app, out, "empty-1440x900")
        wait_for("the Start button", lambda: app.ask(f"start {port}"))
        wait_for("the socket", app.sockets)
        for thread in threads:
            thread.start()
        time.sleep(12)
        take(app, out, "loopback-live-1440x900")
        check(app.ask("select"), "a packet is selected")
        take(app, out, "loopback-packet-1440x900")
        check(app.ask("small"), "the window can be made smaller")
        take(app, out, "loopback-packet-1280x800")
        check(app.ask("profiles"), "the network screen can be opened")
        take(app, out, "network-1280x800")
        app.write("quit")
        check(app.process.wait(10) == 0, "the app quit with exit code 0")
    finally:
        done.set()
        for thread in threads:
            if thread.ident:
                thread.join()
        for sender in senders:
            sender.close()
        app.end()
        shutil.rmtree(home, ignore_errors=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("part", choices=["launch", "pictures"])
    parser.add_argument("--bundle", type=Path, default=BUNDLE)
    parser.add_argument("--app", default=ROOT / "target/debug/olkiv-trace", help="for pictures")
    parser.add_argument("--out", type=Path, default=ROOT / "test-results/pictures")
    parser.add_argument("--seconds", type=int, default=30, help="to watch the first launch")
    options = parser.parse_args()
    if options.part == "pictures":
        pictures(options.app, options.out)
    else:
        print(f"bundle {options.bundle}")
        check_bundle(options.bundle)
        check_method()
        addresses = {info[4][0] for info in socket.getaddrinfo(UPDATE_HOST, 443)}
        check(addresses, f"{UPDATE_HOST} resolves to {sorted(addresses)}")
        with tempfile.TemporaryDirectory(prefix="olkiv-trace-log-") as folder:
            home = Path(folder) / "home"
            print("== Launch 1, default settings")
            launch(options.bundle, Path(folder) / "1.log", options.seconds, home,
                   {(address, "443") for address in addresses})
            settings = home / DATA / "update-settings.json"
            files = sorted(str(path.relative_to(home)) for path in home.rglob("*update*"))
            saved = settings.read_text() if settings.exists() else None
            check(saved is None, f"it saved no settings on its own {files} {saved!r}")
            settings.parent.mkdir(parents=True, exist_ok=True)
            settings.write_text(json.dumps({"autoCheck": False, "introSeen": True}))
            print("== Launch 2, automatic checks off")
            launch(options.bundle, Path(folder) / "2.log", 10, home, set())
    print("RELEASE CHECK OK")


if __name__ == "__main__":
    main()
