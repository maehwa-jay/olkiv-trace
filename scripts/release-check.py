#!/usr/bin/env python3
"""Check the release bundle and launch it the way Finder does, or take pictures of the window.

  launch    the bundle: arm64, signature, contents; `open`, "ui ready" in its log, no network
            socket in the app or its WebKit processes, clean quit; launched twice
  pictures  the page as WebKit draws it, in a window of 1440x900 and 1280x800. Needs a build with the check control
            of src-tauri/src/loopback_check.rs, which the release bundle does not have

Build first: npx --no-install tauri build --bundles app -- --locked

Sends only to 127.0.0.1 and changes nothing. Stops everything it starts. Exits 1 on any difference.
"""

import argparse
import base64
import importlib.util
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
    hooks = [name for name in (b"OLKIV_TRACE_LOOPBACK_CHECK", b"traceCheck") if name in data]
    check(not hooks, "the control for tests is not in it")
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


def launch(bundle, log, seconds):
    apps, web = running(), stability.web_processes()
    opened = output("open", "-n", "--stderr", str(log), str(bundle))
    check(opened.returncode == 0, f"open -n {bundle.name!r} {opened.stderr.strip()}")
    begun = time.monotonic()
    [pid] = wait_for("the process", lambda: running() - apps)
    try:
        wait_for("the UI", lambda: log.exists() and "[trace] ui ready" in log.read_text())
        print(f"ok   its log says that the UI is ready, {time.monotonic() - begun:.1f} s after open")
        # Helpers of other programs that start meanwhile are watched too, which is stricter.
        helpers = stability.web_processes() - web
        check(len(helpers) >= 3, f"PID {pid}, its WebKit processes {sorted(helpers)}")
        seen, samples, begun = set(), 0, time.monotonic()
        while time.monotonic() - begun < seconds:
            seen.update(sockets([pid, *helpers]))
            samples += 1
            time.sleep(0.1)
        check(pid in running(), "it still runs")
        check(not seen, f"no network socket in {samples} samples of lsof over {seconds} s {seen or ''}")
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
        with tempfile.TemporaryDirectory(prefix="olkiv-trace-log-") as folder:
            for number, seconds in enumerate((options.seconds, 5), 1):
                print(f"== Launch {number}")
                launch(options.bundle, Path(folder) / f"{number}.log", seconds)
    print("RELEASE CHECK OK")


if __name__ == "__main__":
    main()
