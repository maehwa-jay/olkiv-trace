#!/usr/bin/env python3
"""Run the built debug app, send it D1 packets over 127.0.0.1 and check what its UI got.

Build first: npm run build && cargo build --locked -p olkiv-trace

Opens the app window for about 15 seconds. The app is operated through its own buttons,
see src-tauri/src/loopback_check.rs. The D1 sender below is a test fixture that can only
reach 127.0.0.1. Everything started here is stopped again. Exits 1 on any difference.
"""

import argparse
import json
import os
import queue
import socket
import subprocess
import sys
import threading
import time
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOOPBACK = "127.0.0.1"
RATE = 60.0
SECONDS = 8
CAMERA = 7
# The rate window of the app, trace_core::metrics::MetricsConfig::DEFAULT_WINDOW.
WINDOW = 2.0
# trace_core::metrics::POSE_LIFETIME.
POSE_LIFETIME = 1.5
# The vector of OLKIV_TRACE_Task_16_Addendum.md, with the values that it gives.
ADDENDUM = (
    bytes.fromhex("D1072D0000E940000120000134A0FF721001770800000000000000001B"),
    {
        "panDeg": 90.0,
        "tiltDeg": -45.5,
        "rollDeg": 2.25,
        "xMm": 1234.5,
        "yMm": -567.75,
        "zMm": 1500.125,
        "zoomRaw": 0,
        "focusRaw": 0,
    },
)


def check(ok, text):
    print(f"{'ok  ' if ok else 'FAIL'} {text}")
    if not ok:
        raise SystemExit(1)


def wait_for(what, condition, seconds=15.0):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.1)
    check(False, f"timed out waiting for {what}")


def d1(number):
    """Packet `number` as bytes, and the values MASTER_PROMPT section 4 gives for them."""
    raw = {
        # Degrees are raw / 32768 and millimetres raw / 64, which floats hold exactly.
        "panDeg": number * 4096 - 983_040,
        "tiltDeg": -number * 1024 - 1,
        "rollDeg": number % 2 * 2 * 73_728 - 73_728,
        "xMm": 79_008 + number,
        "yMm": -36_336 - number * 3,
        "zMm": (-8_388_608, 8_388_607)[number % 2],
        "zoomRaw": number * 1000,
        "focusRaw": 0xFFFFFF - number,
    }
    body = bytes([0xD1, CAMERA])
    for name, value in raw.items():
        body += value.to_bytes(3, "big", signed=not name.endswith("Raw"))
    body += bytes(2)
    payload = body + bytes([(0x40 - sum(body)) % 256])
    scale = {"Deg": 32768, "Mm": 64, "Raw": 1}
    values = {
        name: value / next(by for unit, by in scale.items() if name.endswith(unit))
        for name, value in raw.items()
    }
    return payload, values


class App:
    def __init__(self, binary):
        self.lines = queue.Queue()
        self.ready = threading.Event()
        self.process = subprocess.Popen(
            [binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            env={**os.environ, "OLKIV_TRACE_LOOPBACK_CHECK": "1"},
        )
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        for line in self.process.stdout:
            if line.startswith("[check] "):
                self.lines.put(line.removeprefix("[check] "))
            else:
                print(f"     app: {line.rstrip()}")
                if "ui ready" in line:
                    self.ready.set()

    def write(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def ask(self, command):
        self.write(command)
        try:
            return json.loads(self.lines.get(timeout=10))
        except (queue.Empty, json.JSONDecodeError) as error:
            check(False, f"an answer to {command!r}: {error!r}")

    def sockets(self):
        """The network sockets of the app process, as lsof names them."""
        command = ["lsof", "-nP", "-a", "-p", str(self.process.pid), "-i", "-F", "Pn"]
        fields = subprocess.run(command, capture_output=True, text=True).stdout.split()
        return [field[1:] for field in fields if field[0] == "n"]

    def end(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        probe.bind((LOOPBACK, 0))
        return probe.getsockname()[1]


def send(sender, port, payloads, times):
    start = time.monotonic()
    for number, payload in enumerate(payloads):
        time.sleep(max(0.0, start + number / RATE - time.monotonic()))
        sender.sendto(payload, (LOOPBACK, port))
        times.append(time.monotonic())


def run(app, sender, port):
    wait_for("the UI", app.ready.is_set)
    before = app.ask("screen")
    check(before["status"] == "NOT CAPTURING", f"no capture runs at first: {before['status']}")
    check(set(before["stats"].values()) == {"—"}, "no number is shown before the capture")

    wait_for("the Start button", lambda: app.ask(f"start {port}"))
    wait_for("the socket", app.sockets)
    check(app.sockets() == [f"{LOOPBACK}:{port}"], f"the only socket of the app: {app.sockets()}")

    sender.bind((LOOPBACK, 0))
    source = "{}:{}".format(*sender.getsockname())
    packets = [d1(number) for number in range(int(RATE * SECONDS))] + [ADDENDUM]
    times, log = [], []
    thread = threading.Thread(target=send, args=(sender, port, [p for p, _ in packets], times))
    thread.start()
    while len(times) < len(packets) - RATE / 2:
        log += app.ask("log")
        time.sleep(0.25)
    following = app.ask("screen")["live"]
    check(app.ask("select"), "a packet can be selected while packets arrive")
    live = app.ask("screen")
    check(app.ask("live"), "the live position can be shown again")
    thread.join()
    check_live(app, following, packets, times[-1])

    def all_logged():
        log.extend(app.ask("log"))
        return sum(len(json.loads(line).get("packets", [])) for line in log) >= len(packets)

    wait_for("all packets in the UI", all_logged)
    check(app.ask("stop"), "the Stop button can be pressed")
    stopped = wait_for(
        "the end of the capture",
        lambda: (screen := app.ask("screen"))["status"] == "STOPPED" and screen,
    )
    log += app.ask("log")
    check(app.sockets() == [], "the app has no socket after the stop")

    entries = [json.loads(line) for line in log]
    check(not any(entry.get("full") for entry in entries), "the log is complete")
    compare(entries, packets, times, source, port)
    compare_screen(live, stopped, entries, packets, source, port)
    check_events(app.ask("stores")["useEvents"], port)


def check_events(store, port):
    """The event log of the UI (addendum V8) holds each change of this run once."""
    events = [entry["event"] for entry in store["entries"]]
    print(f"     event log {[event['code'] for event in events]}")
    # The stop comes about 2 s after the last packet. Whether the streams already count as
    # stopped by then depends on the stale time of the metrics, so both are right.
    begun = ["CAPTURE_STARTED", "UDP_FIRST", "VALID_D1"]
    allowed = [begun + ["CAPTURE_STOPPED"], begun + ["UDP_STOPPED", "CAPTURE_STOPPED"]]
    codes = [event["code"] for event in events]
    check(codes in allowed, f"the event log is one of {allowed}")
    check(events[0] == {"code": "CAPTURE_STARTED", "provider": "DIRECT_UDP", "interface": None},
          "the start names Direct UDP on every interface")
    times = [entry["unixMillis"] for entry in store["entries"]]
    check(times == sorted(times) and store["dropped"] == 0, "in time order, nothing dropped")


def axes(values):
    """The six values as the screen writes them."""
    names = ["xMm", "yMm", "zMm", "panDeg", "tiltDeg", "rollDeg"]
    labels = ["X / mm", "Y / mm", "Z / mm", "PAN / °", "TILT / °", "ROLL / °"]
    return {label: three_places(values[name]) for label, name in zip(labels, names)}


def check_live(app, following, packets, sent_at):
    """The position follows the packets and goes when they stop."""
    check(following["state"] == "VALID_D1", "state while packets arrive: VALID_D1")
    sent = [axes(values) for _, values in packets]
    check(following["axes"] in sent, f"the live position is one that was sent: {following['axes']}")

    last, hidden = axes(ADDENDUM[1]), dict.fromkeys(axes(ADDENDUM[1]), "—")
    seen, screen = 0.0, None
    while time.monotonic() - sent_at < POSE_LIFETIME + 2:
        asked = time.monotonic() - sent_at
        screen = app.ask("screen")["live"]
        if screen["axes"] == last:
            seen = asked
        elif seen:
            break
        time.sleep(0.02)
    check(seen, f"the live position is the vector of the addendum: {last}")
    gone = time.monotonic() - sent_at
    check(screen["axes"] == hidden, "then every value is hidden")
    check(screen["state"] == "UDP_STOPPED", f"state after the last packet: {screen['state']}")
    check(
        POSE_LIFETIME - 0.2 < seen < gone < POSE_LIFETIME + 0.3,
        f"last seen {seen:.2f} s and hidden {gone:.2f} s after the last valid D1",
    )
    counts = [f"{len(packets)}", f"{len(packets)}", "0", "0", "0"]
    check(screen["received"][:5] == counts, f"counters on the screen: {screen['received']}")


def compare(entries, packets, times, source, port):
    got = [packet for entry in entries for packet in entry["packets"]]
    numbers = [entry["latest"]["batch"] for entry in entries]
    check(numbers == list(range(1, len(numbers) + 1)), f"{len(numbers)} batches without a gap")
    check(entries[-1]["latest"]["last"], "the last batch arrived")
    check(len(got) == len(packets), f"packets sent {len(packets)}, in the UI {len(got)}")

    flow = {"src": source, "dst": {"address": LOOPBACK, "port": port}}
    for number, (packet, (payload, values)) in enumerate(zip(got, packets)):
        name = f"packet {number + 1}"
        if packet["payloadHex"] != payload.hex().upper():
            check(False, f"{name}: payload {packet['payloadHex']}, sent {payload.hex()}")
        decoded = {key: packet["d1"][key] for key in values}
        if decoded != values or packet["d1"]["cameraId"] != CAMERA:
            check(False, f"{name}: decoded {packet['d1']}, sent {values}")
        if {key: packet["flow"][key] for key in flow} != flow:
            check(False, f"{name}: flow {packet['flow']}, sent {flow}")
    print(f"     first {got[0]['payloadHex']}\n           {packets[0][1]}")
    print(f"     last  {got[-1]['payloadHex']}\n           {packets[-1][1]}")
    check(True, f"all payloads and decoded values are identical, camera {CAMERA}")
    check(True, f"all endpoints are {source} -> {LOOPBACK}:{port}")

    stats = entries[-1]["latest"]["stats"]
    check(stats["receivedPackets"] == len(packets), f"received {stats['receivedPackets']}")
    check(stats["queueDrops"] == 0, "no app drop")
    streams = entries[-1]["latest"]["metrics"]["streams"]
    check(len(streams) == 1 and streams[0]["checksumErrors"] == 0, "one stream, no checksum error")
    reception = entries[-1]["latest"]["metrics"]["reception"]
    counted = [reception[name] for name in ("validPackets", "checksumErrors", "otherPackets")]
    check(counted == [len(packets), 0, 0], f"valid D1, checksum errors, other UDP: {counted}")

    # Batches from the time when packets were arriving for a full window.
    last_at = got[-1]["atMs"]
    rates = [
        entry["latest"]["metrics"]["streams"][0]["pps"]
        for entry in entries
        if got[0]["atMs"] + WINDOW * 1000 + 100 < entry["latest"]["elapsedMs"] < last_at
    ]
    sent = (len(times) - 1) / (times[-1] - times[0])
    check(
        len(rates) > 10 and all(rate and abs(rate - sent) <= 1.0 for rate in rates),
        f"sent {sent:.2f} pps, UI {min(rates):.2f} to {max(rates):.2f} pps in {len(rates)} batches",
    )


def three_places(value):
    """Rounds halves away from zero as toFixed does in the UI. Python rounds them to even."""
    return str(Decimal(value).quantize(Decimal("0.001"), ROUND_HALF_UP))


def compare_screen(live, stopped, entries, packets, source, port):
    """The texts on the screen are those of one of the sent packets and one of the batches."""
    print(f"     live screen    {json.dumps(live, ensure_ascii=False)}")
    print(f"     stopped screen {json.dumps(stopped, ensure_ascii=False)}")
    check(live["status"] == "CAPTURING", "status while packets arrive: CAPTURING")

    shown = live["inspector"]
    payloads = [payload.hex().upper() for payload, _ in packets]
    check(shown["payload"] in payloads, "the Inspector shows the bytes of a sent packet")
    values = packets[payloads.index(shown["payload"])][1]
    labels = {
        "PAN / °": three_places(values["panDeg"]),
        "TILT / °": three_places(values["tiltDeg"]),
        "ROLL / °": three_places(values["rollDeg"]),
        "X / mm": three_places(values["xMm"]),
        "Y / mm": three_places(values["yMm"]),
        "Z / mm": three_places(values["zMm"]),
        "Zoom": f"{int(values['zoomRaw']):,}",
        "Focus": f"{int(values['focusRaw']):,}",
        "Source": source.split(":")[0],
        "UDP src port": source.split(":")[1],
        "Destination": LOOPBACK,
        "UDP dst port": str(port),
    }
    wrong = {name: (shown.get(name), text) for name, text in labels.items() if shown.get(name) != text}
    check(not wrong, f"the Inspector shows its values and endpoint (shown, sent): {wrong or 'same'}")

    rate = next(value for name, value in live["stats"].items() if f"CAM {CAMERA:02}" in name)
    logged = {
        f"{stream['pps']:.2f}pps"
        for entry in entries
        for stream in entry["latest"]["metrics"]["streams"]
        if stream["pps"] is not None
    }
    check(rate in logged, f"the rate on the screen is a logged one: {rate}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("app", nargs="?", default=ROOT / "target/debug/olkiv-trace")
    parser.add_argument("--port", type=int, help="default: a free port chosen by macOS")
    options = parser.parse_args()
    port = options.port or free_port()

    print(f"app {options.app}, port {port}")
    app = App(options.app)
    print(f"     PID {app.process.pid}")
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sender:
            run(app, sender, port)
        app.write("quit")
        check(app.process.wait(10) == 0, "the app quit with exit code 0")
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as again:
            again.bind((LOOPBACK, port))
        check(True, f"port {port} is free again")
    finally:
        app.end()
    print("LOOPBACK CHECK OK")


if __name__ == "__main__":
    sys.exit(main())
