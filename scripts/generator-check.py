#!/usr/bin/env python3
"""Run the built debug app, let its test generator send to 127.0.0.1 and count what arrives.

Build first: npm run build && cargo build --locked -p olkiv-trace

Opens the app window for about one minute. The app is operated through its own buttons, see
src-tauri/src/loopback_check.rs, which knows no other address than 127.0.0.1. The receiver
below shares no code with the app. Everything started here is stopped again. Exits 1 on any
difference.
"""

import importlib.util
import re
import socket
import sys
import threading
import time
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "loopback_check", Path(__file__).with_name("loopback-check.py")
)
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
LOOPBACK, check, wait_for = base.LOOPBACK, base.check, base.wait_for

SECONDS, PERIOD, TRAVEL = 10, 4.0, 10.0
# Raw units of the Free-D contract: degrees times 32768, millimetres times 64.
PAN = int(-45.5 * 32768)
OTHERS = [int(12.25 * 32768), -32768, int(1234.5 * 64), int(-567.75 * 64), int(1500.125 * 64)]
LENS = [1000, 65535]


class Receiver:
    """Notes every datagram with its time and its sender."""

    def __init__(self):
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 20)
        self.socket.bind((LOOPBACK, 0))
        self.socket.settimeout(0.2)
        self.port = self.socket.getsockname()[1]
        self.got = []
        self.open = True
        self.thread = threading.Thread(target=self._read, daemon=True)
        self.thread.start()

    def _read(self):
        while self.open:
            try:
                payload, sender = self.socket.recvfrom(2048)
            except TimeoutError:
                continue
            self.got.append((time.monotonic(), sender, payload))

    def close(self):
        self.open = False
        self.thread.join()
        self.socket.close()


def expect_silence(receiver, what, seconds=1.0):
    count = len(receiver.got)
    time.sleep(seconds)
    check(len(receiver.got) == count, f"nothing arrives {what} ({seconds:g} s)")


def pan_of(number, rate):
    """Raw pan of packet `number`: there and back in each period."""
    turn = number / rate / PERIOD % 1
    return PAN + TRAVEL * 32768 * (2 * turn if turn < 0.5 else 2 - 2 * turn)


def check_bytes(got, rate, every_number):
    """Every packet is the one for its turn. Skipped turns are found by the pan value."""
    worst, number = 0.0, 0
    for _, _, payload in got:
        fields = [payload[at : at + 3] for at in range(2, 26, 3)]
        signed = [int.from_bytes(field, "big", signed=True) for field in fields[:6]]
        lens = [int.from_bytes(field, "big") for field in fields[6:]]
        fixed = len(payload) == 29 and payload[:2] == b"\xd1\x07" and payload[26:28] == bytes(2)
        if not fixed or sum(payload) % 256 != 0x40 or signed[1:] != OTHERS or lens != LENS:
            check(False, f"packet {number}: {payload.hex()}")
        while not every_number and abs(signed[0] - pan_of(number, rate)) > 1 and number < 2000:
            number += 1
        worst = max(worst, abs(signed[0] - pan_of(number, rate)))
        number += 1
    check(worst <= 1, f"bytes of {len(got)} packets as computed here, pan within {worst:.2f} raw units")


def numbers(text):
    return [int(number.replace(",", "")) for number in re.findall(r"[\d,]+", text)]


def begin(app, port, rate):
    wait_for("the form", lambda: app.ask(f"generate {port} {rate}"))
    wait_for("the plan", lambda: app.ask("signal")["plan"])


def whole_run(app, receiver, rate):
    print(f"-- {rate} Hz for {SECONDS} s")
    before = len(receiver.got)
    begin(app, receiver.port, rate)
    expect_silence(receiver, "while the plan waits for the confirmation")
    check(app.ask("approve"), "the confirmation and the button can be pressed")
    sending = wait_for("the banner", lambda: (now := app.ask("signal"))["banner"] and now)
    print(f"     {sending['banner']}")
    print(f"     sockets: {app.sockets()}")
    ended = wait_for("the end", lambda: (now := app.ask("signal"))["ended"] and now, SECONDS + 5)
    time.sleep(0.3)
    got = receiver.got[before:]
    check(ended["ended"] == "The test signal ended after its set time.", ended["ended"])
    check(ended["banner"] is None, "the banner is gone")
    (sent, planned), (errors,), (skipped,) = map(numbers, ended["counters"])
    print(f"     planned {planned}, sent {sent}, send errors {errors}, skipped {skipped}, received {len(got)}")
    check(abs(planned - float(rate) * SECONDS) <= 1, f"planned is {rate} x {SECONDS}")
    check(sent + errors + skipped == planned, "every planned packet is accounted for")
    check(len(got) == sent, "every datagram that was sent has arrived")
    check(len({sender for _, sender, _ in got}) == 1, f"one sender: {got[0][1]}")
    check_bytes(got, float(rate), skipped == 0)
    times = [at for at, _, _ in got]
    measured = (len(got) - 1) / (times[-1] - times[0])
    gaps = [late - early for early, late in zip(times, times[1:])]
    print(f"     shortest and longest interval {min(gaps) * 1000:.2f} and {max(gaps) * 1000:.2f} ms")
    if skipped == 0:
        check(abs(measured - float(rate)) < 0.2, f"measured {measured:.3f} pps")
    check(app.sockets() == [], "the app has no socket after the end")
    expect_silence(receiver, "after the end")
    return skipped


def cut_short(app, receiver, how, end):
    print(f"-- {how}")
    begin(app, receiver.port, "60")
    before = len(receiver.got)
    check(app.ask("approve"), "started")
    wait_for("two seconds of packets", lambda: len(receiver.got) - before > 120)
    end()
    time.sleep(0.3)
    expect_silence(receiver, f"after {how}", 2.0)
    return len(receiver.got) - before


def run(app, receiver):
    wait_for("the UI", app.ready.is_set)
    check(app.sockets() == [], "the app has no socket at first")
    expect_silence(receiver, "before a start")
    skipped = [whole_run(app, receiver, rate) for rate in ("50", "59.94", "60")]

    count = cut_short(
        app, receiver, "the stop button", lambda: check(app.ask("end-signal"), "stop pressed")
    )
    ended = app.ask("signal")
    check(ended["ended"] == "The test signal was stopped.", ended["ended"])
    check(numbers(ended["counters"][0])[0] == count, f"sent {count}, received {count}")

    app.ready.clear()
    cut_short(app, receiver, "a reload of the page", lambda: check(app.ask("reload"), "reloaded"))
    wait_for("the UI", app.ready.is_set)
    after = app.ask("signal")
    check(after["banner"] is None, "no signal runs after the reload")

    print("-- the own capture marks the signal")
    port = base.free_port()
    wait_for("the Start button", lambda: app.ask(f"start {port}"))
    wait_for("the capture socket", app.sockets)
    begin(app, port, "60")
    check(app.ask("approve"), "started")
    wait_for("the banner", lambda: app.ask("signal")["banner"])
    time.sleep(1)
    check(app.ask("capture-view"), "the packet table is opened")
    tags = wait_for("the packets", lambda: app.ask("signal")["tags"])
    check(tags == ["TEST D1"], f"the kinds in the packet table: {tags}")
    check(app.ask("end-signal"), "stopped from another screen")
    wait_for("the end of the signal", lambda: app.ask("signal")["banner"] is None)
    check(app.ask("stop"), "the capture is stopped")

    def quit_app():
        app.write("quit")
        check(app.process.wait(10) == 0, "the app quit with exit code 0")

    cut_short(app, receiver, "the end of the app", quit_app)
    return skipped


def main():
    binary = sys.argv[1] if len(sys.argv) > 1 else base.ROOT / "target/debug/olkiv-trace"
    receiver = Receiver()
    print(f"app {binary}, receiver {LOOPBACK}:{receiver.port}")
    app = base.App(binary)
    print(f"     PID {app.process.pid}")
    try:
        skipped = run(app, receiver)
    finally:
        app.end()
        receiver.close()
    print(f"GENERATOR CHECK OK, skipped packets at 50, 59.94 and 60 Hz: {skipped}")


if __name__ == "__main__":
    sys.exit(main())
