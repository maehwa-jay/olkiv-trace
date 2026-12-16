#!/usr/bin/env python3
"""Restart, clean end and load of the built debug app, in its real window over 127.0.0.1.

Build first: npm run build && cargo build --locked -p olkiv-trace

Uses an empty home folder of its own, so the profiles and recordings of the user stay
untouched. Stops everything it starts. Exits 1 on any difference.
"""

import argparse
import importlib.util
import json
import os
import re
import shutil
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("loopback", ROOT / "scripts/loopback-check.py")
loopback = importlib.util.module_from_spec(spec)
spec.loader.exec_module(loopback)
check, wait_for, d1 = loopback.check, loopback.wait_for, loopback.d1

STREAMS = 10
RATE = 60.0
SAMPLE_SECONDS = 5
# The highest rate of the test generator, src-tauri/src/loopback_check.rs enters it.
SIGNAL_RATE = 120


def start_app(binary):
    app = loopback.App(binary)
    print(f"     PID {app.process.pid}")
    wait_for("the UI", app.ready.is_set)
    wait_for("the stores", lambda: (app.ask("stores") or {}).get("useCapture", {}).get("nics"))
    return app


def contents(app):
    stores = app.ask("stores")
    del stores["useCapture"]["nicsReadAt"]
    # The adapters of this Mac may change in the meantime.
    del stores["useCapture"]["nics"]
    return stores


def differences(before, after, path=""):
    """The values that differ, so that a failure names them."""
    if isinstance(before, dict) and isinstance(after, dict):
        for key in sorted(before.keys() | after.keys()):
            yield from differences(before.get(key), after.get(key), f"{path}.{key}")
    elif before != after:
        yield f"{path}: {json.dumps(before)[:200]} -> {json.dumps(after)[:200]}"


def quit_app(app, port):
    app.write("quit")
    check(app.process.wait(10) == 0, "the app quit with exit code 0")
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as again:
        again.bind((loopback.LOOPBACK, port))
    check(True, f"port {port} is free again")


def restart(binary, home, port):
    print("== Demo and Live")
    data = home / "Library/Application Support/com.olkivlabs.trace"
    data.mkdir(parents=True)
    shutil.copy(ROOT / "crates/trace-core/tests/fixtures/profiles-task07.json", data / "profiles.json")
    saved = (data / "profiles.json").read_bytes()
    app = start_app(binary)
    try:
        fresh = contents(app)
        check(app.ask("screen")["page"]["demo"] is None, "the app starts in Live")
        check(app.ask("demo"), "Demo can be chosen")
        wait_for("Demo", lambda: app.ask("screen")["page"]["demo"])
        wait_for("the Demo adapter", lambda: app.ask(f"start {port}"))
        wait_for("simulated packets", lambda: app.ask("screen")["status"] == "CAPTURING")
        time.sleep(1)
        check(app.sockets() == [], "the simulated capture opens no socket")
        check("192.0.2.21" in json.dumps(app.ask("stores")), "the stores hold simulated values")
        # The old page clears the hash before it goes, so only the start of the new one counts.
        app.ready.clear()
        check(app.ask("live-mode"), "Live can be chosen")
        wait_for("the new page", app.ready.is_set)
        wait_for("Live", lambda: app.ask("screen")["page"]["hash"] == "")
        wait_for("the stores", lambda: (app.ask("stores") or {}).get("useCapture", {}).get("nics"))
        back = contents(app)
        for difference in differences(fresh, back):
            print(f"     {difference}")
        check(back == fresh, "after Demo, every store is as after the start")

        print("== End during a capture with a recording")
        app.ask("korean")
        app.ask("widen")
        wait_for("the Start button", lambda: app.ask(f"start {port}"))
        wait_for("the socket", app.sockets)
        wait_for("the Record button", lambda: app.ask("record"))
        folder = data / "recordings"
        wait_for("the recording", lambda: list(folder.glob("*.jsonl")))
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sender:
            for number in range(120):
                sender.sendto(d1(number)[0], (loopback.LOOPBACK, port))
                time.sleep(1 / RATE)
        shown = app.ask("screen")["page"]
        quit_app(app, port)
    finally:
        app.end()
    [file] = folder.glob("*.jsonl")
    lines = [json.loads(line) for line in file.read_text().splitlines()]
    packets = [line["payloadHex"] for line in lines if "payloadHex" in line]
    check(
        packets == [d1(number)[0].hex().upper() for number in range(120)],
        f"the recording holds all {len(packets)} packets, unchanged",
    )
    info = json.loads((folder / f"{file.name}.info").read_text())
    check(info["recording"]["state"] == "STOPPED", "its session data was saved at the end")

    print("== Restart")
    app = start_app(binary)
    try:
        screen = app.ask("screen")
        check(screen["page"] == shown and shown["lang"] == "ko", f"layout and language: {shown}")
        check(set(screen["stats"].values()) == {"—"}, "no number is shown")
        check(app.sockets() == [], "nothing listens or sends")
        app.ask("profiles")

        def profiles():
            return app.ask("stores")["useProfiles"]["profiles"]

        names = [stored["profile"]["name"] for stored in wait_for("the profiles", profiles)]
        wanted = [stored["profile"]["name"] for stored in json.loads(saved)["profiles"]]
        check(names == wanted, f"the saved profiles are there: {names}")
        check((data / "profiles.json").read_bytes() == saved, "their file is unchanged")
        check(app.sockets() == [], "nothing listens or sends")
        app.write("quit")
        check(app.process.wait(10) == 0, "the app quit with exit code 0")
    finally:
        app.end()


def web_processes():
    listed = subprocess.run(["ps", "-axo", "pid=,comm="], capture_output=True, text=True).stdout
    return {int(line.split()[0]) for line in listed.splitlines() if "com.apple.WebKit." in line}


def usage(pids):
    """Resident memory in MB and CPU seconds since the start, for each process."""
    command = ["ps", "-o", "pid=,rss=,time=", "-p", ",".join(map(str, pids))]
    result = {}
    for line in subprocess.run(command, capture_output=True, text=True).stdout.splitlines():
        pid, rss, used = line.split()
        seconds = 0.0
        for part in used.replace("-", ":").split(":"):
            seconds = seconds * 60 + float(part)
        result[int(pid)] = (int(rss) / 1024, seconds)
    return result


def kernel_drops():
    """Datagrams that macOS discarded because a socket buffer was full, system-wide."""
    text = subprocess.run(["netstat", "-s", "-p", "udp"], capture_output=True, text=True).stdout
    return int(re.search(r"(\d+) dropped due to full socket buffers", text)[1])


def begin_signal(app, port):
    """Test signal of the app to its own capture."""
    wait_for("the form", lambda: app.ask(f"generate-long {port}"))
    wait_for("the plan", lambda: app.ask("signal")["plan"])
    check(app.ask("approve"), "the test signal is confirmed")
    wait_for("the banner", lambda: app.ask("signal")["banner"])


def begin_ping(app):
    """Continuous ping of 127.0.0.1."""
    wait_for("the ping form", lambda: app.ask("ping"))
    wait_for("the approved ping", lambda: app.ask("approve-ping"))
    wait_for("the ping", lambda: app.ask("stores")["useReach"]["ping"])


def expect_silence(app, port, what):
    """Nothing is open any more, and nothing arrives at the port that the signal was for."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as listener:
        listener.bind((loopback.LOOPBACK, port))
        listener.settimeout(2)
        try:
            check(False, f"after {what}: {listener.recv(2048).hex()} arrived")
        except TimeoutError:
            check(True, f"nothing arrives after {what} (2 s)")
    if app.process.poll() is None:
        check(app.sockets() == [], f"the app has no network socket after {what}")


def compare_signal(app, count, received):
    """The app received its own signal as well. Its counters and the ping are right."""
    signal = app.ask("stores")["useGenerator"]["status"]
    print(
        f"     signal: sent {signal['sent']}, send errors {signal['sendErrors']}, "
        f"skipped {signal['skipped']}"
    )
    check(signal["reason"]["code"] == "REQUESTED", "the signal ran until it was stopped")
    check(signal["sendErrors"] == 0, "no send error")
    check(received == count + signal["sent"], "every datagram of both was received")
    return signal


def load(binary, port, seconds, together=False):
    print(f"== {STREAMS} streams at {RATE:.0f} pps for {seconds} s")
    if together:
        print(f"   and the test generator at {SIGNAL_RATE} pps, and a ping each second")
    before = web_processes()
    app = start_app(binary)
    senders = [socket.socket(socket.AF_INET, socket.SOCK_DGRAM) for _ in range(STREAMS)]
    try:
        # Helpers of other programs that start meanwhile would only make the numbers worse.
        pids = [app.process.pid, *sorted(web_processes() - before)]
        print(f"     measured: app and its WebKit processes {pids}")
        wait_for("the Start button", lambda: app.ask(f"start {port}"))
        wait_for("the socket", app.sockets)
        dropped = kernel_drops()
        signal_began = time.monotonic()
        if together:
            begin_signal(app, port)
            begin_ping(app)
            print(f"     sockets: {app.sockets()}")
        count = int(RATE * seconds)
        payloads = []
        for camera in range(STREAMS):
            body = bytearray(d1(camera)[0][:28])
            body[1] = camera
            payloads.append(bytes(body) + bytes([(0x40 - sum(body)) % 256]))

        begun = time.monotonic()

        def send():
            for number in range(count):
                time.sleep(max(0.0, begun + number / RATE - time.monotonic()))
                for sender, payload in zip(senders, payloads):
                    sender.sendto(payload, (loopback.LOOPBACK, port))

        thread = threading.Thread(target=send)
        thread.start()
        samples, last = [], usage(pids)
        last_at, log_open = begun, True
        while thread.is_alive():
            thread.join(SAMPLE_SECONDS)
            if log_open:
                # Bounded by src/lib/uiLog.ts. Reading it frees the page of it.
                log_open = not any('{"full":true}' == line for line in app.ask("log"))
            now, current = time.monotonic(), usage(pids)
            if now - last_at < SAMPLE_SECONDS / 2:
                continue
            cpu = [100 * (current[p][1] - last[p][1]) / (now - last_at) for p in pids]
            memory = [current[p][0] for p in pids]
            samples.append((now - begun, cpu, memory))
            last, last_at = current, now
            if len(samples) % 6 == 1:
                each = " ".join(f"{c:.0f}%/{m:.0f}MB" for c, m in zip(cpu, memory))
                print(f"     {now - begun:5.0f} s  CPU/memory of each: {each}")
        spent = time.monotonic() - begun
        time.sleep(0.5)
        sent, signal = count * STREAMS, None
        if together:
            report = app.ask("stores")["useReach"]["ping"]
            check(app.ask("end-signal"), "the signal is stopped on another screen")
            wait_for("its end", lambda: app.ask("signal")["banner"] is None)
            signal_time = time.monotonic() - signal_began
            time.sleep(0.5)
        screen = app.ask("stores")["useCapture"]["live"]["latest"]
        stats, streams = screen["stats"], screen["metrics"]["streams"]
        if together:
            signal = compare_signal(app, sent, stats["receivedPackets"])
            check(signal["sent"] > SIGNAL_RATE * seconds * 0.95, "at no less than 95% of its rate")
            check(signal["sent"] <= SIGNAL_RATE * signal_time + 1, "and not faster than typed")
            check_ping(report, seconds)
            sent += signal["sent"]
        dropped = kernel_drops() - dropped

        total_cpu = [sum(cpu) for _, cpu, _ in samples]
        total_memory = [sum(memory) for _, _, memory in samples]
        print(
            f"     sent {sent}, received {stats['receivedPackets']}, app drops "
            f"{stats['queueDrops']}, kernel drops (whole system) {dropped}, "
            f"left out of the display {screen['omittedPackets']}"
        )
        print(
            f"     throughput {stats['receivedPackets'] / spent:.1f} packets/s, "
            f"{stats['receivedBytes'] * 8 / spent / 1000:.1f} kbit/s payload"
        )
        print(
            f"     CPU of one core: average {sum(total_cpu) / len(total_cpu):.1f}%, "
            f"highest {max(total_cpu):.1f}%"
        )
        print(
            f"     memory: first {total_memory[0]:.0f} MB, highest {max(total_memory):.0f} MB, "
            f"last {total_memory[-1]:.0f} MB"
        )
        check(stats["receivedPackets"] + dropped >= sent, "every datagram was received or counted")
        check(stats["receivedPackets"] == sent, "none was lost")
        check(stats["queueDrops"] == 0, "no app drop")
        check(len(streams) == STREAMS + together, f"{len(streams)} streams")
        if together:
            own = f"{signal['path']['source']}:{signal['sourcePort']}"
            [mine] = [stream for stream in streams if stream["key"]["src"] == own]
            check(mine["validPackets"] == signal["sent"], "the signal is a stream of its own")
            streams.remove(mine)
        each = {stream["validPackets"] for stream in streams}
        check(each == {count}, f"valid D1 packets of each stream: {each}")
        # The history of the display is full after 17 s, so memory should settle early.
        third = len(total_memory) // 3
        middle, end = (
            sorted(part)[len(part) // 2] for part in (total_memory[third:-third], total_memory[-third:])
        )
        check(
            end < middle * 1.15 + 20,
            f"memory settles: middle third {middle:.0f} MB, last third {end:.0f} MB",
        )
        if together:
            check(app.ask("stores")["useReach"]["ping"]["state"] == "RUNNING", "the ping goes on")
            end_while_sending(app, port)
            return
        check(app.ask("stop"), "the Stop button can be pressed")
        wait_for("the released port", lambda: app.sockets() == [])
        quit_app(app, port)
    finally:
        for sender in senders:
            sender.close()
        app.end()


def check_ping(report, seconds):
    """The ping of `stores` ran beside everything else."""
    rtt, replied = report["rtt"], report["replied"]
    print(
        f"     ping: sent {report['sent']}, replied {replied}, "
        f"{rtt['minMs']:.2f} / {rtt['avgMs']:.2f} / {rtt['maxMs']:.2f} ms"
    )
    check(report["state"] == "RUNNING", "the ping still runs")
    check(report["sent"] >= seconds - 1, f"one request each second for {seconds} s")
    check(replied >= report["sent"] - 1, "each was answered, or waits for its answer")


def end_while_sending(app, port):
    """Capture, signal and ping run when the page is loaded again, and when the app quits."""
    print("== Reload and end while everything runs")

    def filled():
        """Whether the capture has received packets of the signal."""
        latest = app.ask("stores")["useCapture"]["live"]["latest"]
        return latest and latest["stats"]["receivedPackets"] > 120

    check(app.ask("stop"), "the capture is stopped")
    wait_for("the released port", lambda: f"{loopback.LOOPBACK}:{port}" not in app.sockets())
    wait_for("the Start button", lambda: app.ask(f"start {port}"))
    # The ping of the load run still goes on.
    begin_signal(app, port)
    wait_for("packets", filled)
    check(len(app.sockets()) == 3, f"capture, signal and ping are open: {app.sockets()}")
    app.ready.clear()
    check(app.ask("reload"), "the page is loaded again")
    wait_for("the UI", app.ready.is_set)
    expect_silence(app, port, "a reload of the page")
    stores = app.ask("stores")
    check(stores["useGenerator"]["status"] is None, "the new page has no signal")
    check(stores["useReach"]["ping"] is None, "and no ping")

    wait_for("the Start button", lambda: app.ask(f"start {port}"))
    begin_signal(app, port)
    begin_ping(app)
    wait_for("packets", filled)
    check(len(app.sockets()) == 3, f"capture, signal and ping are open: {app.sockets()}")
    app.write("quit")
    check(app.process.wait(10) == 0, "the app quit with exit code 0")
    expect_silence(app, port, "the end of the app")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("part", choices=["restart", "load", "together"])
    parser.add_argument("--app", default=ROOT / "target/debug/olkiv-trace")
    parser.add_argument("--seconds", type=int, default=300, help="of the load")
    options = parser.parse_args()
    home = Path(tempfile.mkdtemp(prefix="olkiv-trace-home-"))
    # The second one is for WebKit, which keeps layout and language.
    os.environ.update(HOME=str(home), CFFIXED_USER_HOME=str(home))
    try:
        if options.part == "restart":
            restart(options.app, home, loopback.free_port())
        else:
            together = options.part == "together"
            load(options.app, loopback.free_port(), options.seconds, together)
    finally:
        shutil.rmtree(home, ignore_errors=True)
    print("STABILITY CHECK OK")


if __name__ == "__main__":
    main()
