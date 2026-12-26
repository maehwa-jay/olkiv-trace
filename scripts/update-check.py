#!/usr/bin/env python3
"""Update a real app bundle from a server on 127.0.0.1, with keys made for this check only.

Builds two debug bundles, an old one (CHECK_OLD) and a new one (CHECK_NEW), signs the new
one with a fresh key pair and serves its manifest from this script. The old bundle is
started with the check control of src-tauri/src/loopback_check.rs and operated through its
buttons, in this order:

  1. the note of the first start; an automatic check that cannot connect stays quiet,
     a check by hand says why
  2. a package signed with another key is refused, the bundle stays unchanged
  3. a manifest that announces another version than the one signed is refused
  4. installing is refused while a capture runs
  5. the update is installed: the bundle holds the new version
  6. Restart now ends the old process and starts the bundle, which holds the new version

Only debug builds read OLKIV_TRACE_UPDATE_ENDPOINT and OLKIV_TRACE_UPDATE_PUBKEY, so a
release build always uses trace.olkivlabs.io and the key in tauri.conf.json. The real
signing key is not used here. Everything stays on 127.0.0.1 and under a temporary folder;
the app runs with a temporary HOME. Exits 1 on any difference.
"""

import argparse
import hashlib
import http.server
import importlib.util
import json
import os
import plistlib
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
check, wait_for, App = loopback.check, loopback.wait_for, loopback.App

LOOPBACK = "127.0.0.1"
CHECK_OLD = "0.0.1"
CHECK_NEW = "0.0.2"
NAME = "OLKIV TRACE.app"
BUILT = ROOT / "target/debug/bundle/macos" / NAME
FIRST_CHECK_S = 5


def run(*command, **options):
    result = subprocess.run(command, capture_output=True, text=True, **options)
    said = f"{' '.join(map(str, command[:5]))} …"
    check(result.returncode == 0, said if result.returncode == 0 else f"{said} {result.stderr[-600:]}")
    return result.stdout


def build(version):
    config = json.dumps({"version": version})
    run("npx", "--no-install", "tauri", "build", "--debug", "--bundles", "app", "--config", config,
        cwd=ROOT)
    check(plist(BUILT)["CFBundleShortVersionString"] == version, f"built a bundle of {version}")


def plist(bundle):
    with open(bundle / "Contents/Info.plist", "rb") as file:
        return plistlib.load(file)


def digest(bundle):
    return hashlib.sha256((bundle / "Contents/MacOS/olkiv-trace").read_bytes()).hexdigest()


def key_pair(folder, name):
    key = folder / f"{name}.key"
    run("npx", "--no-install", "tauri", "signer", "generate", "-w", str(key), "-p", "", "--ci",
        cwd=ROOT)
    return key, (folder / f"{name}.key.pub").read_text().strip()


def sign(key, package, version):
    run("npx", "--no-install", "tauri", "signer", "sign", "-f", str(key), "-p", "",
        "--app-version", version, str(package), cwd=ROOT)
    return Path(f"{package}.sig").read_text().strip()


class Server:
    """Answers /latest.json with `manifest`, or drops the connection while `down`."""

    def __init__(self, folder):
        self.manifest, self.down, self.requests = None, False, []
        server = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                server.requests.append((self.path, dict(self.headers)))
                if server.down:
                    self.close_connection = True
                    self.connection.shutdown(socket.SHUT_RDWR)
                    return
                if self.path == "/latest.json":
                    body = json.dumps(server.manifest).encode()
                elif self.path == "/new.app.tar.gz":
                    body = (folder / "new.app.tar.gz").read_bytes()
                else:
                    self.send_error(404)
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *_):
                pass

        self.http = http.server.ThreadingHTTPServer((LOOPBACK, 0), Handler)
        self.port = self.http.server_address[1]
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def offer(self, version, signature):
        self.manifest = {
            "version": version,
            "notes": "- Check release",
            "pub_date": "2026-12-27T09:00:00Z",
            "platforms": {
                "darwin-aarch64": {
                    "signature": signature,
                    "url": f"http://{LOOPBACK}:{self.port}/new.app.tar.gz",
                }
            },
        }


class UpdateApp(App):
    """Reads the log apart from the answers: the warning that the updater prints for an
    http endpoint would otherwise run into an answer line."""

    def __init__(self, binary):
        self.lines = loopback.queue.Queue()
        self.ready = threading.Event()
        self.process = subprocess.Popen(
            [binary],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env={**os.environ, "OLKIV_TRACE_LOOPBACK_CHECK": "1"},
        )
        for read in (self._read, self._log):
            threading.Thread(target=read, daemon=True).start()

    def _log(self):
        for line in self.process.stderr:
            if "WARNING" not in line:
                print(f"     app: {line.rstrip()}")
            if "ui ready" in line:
                self.ready.set()


def state(app):
    return app.ask("update-state")


def wait_state(app, what, condition, seconds=30.0):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        now = state(app)
        if condition(now):
            return now
        time.sleep(0.2)
    check(False, f"timed out waiting for {what}: {now}")


def wait_for_quietly(condition, seconds):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if condition():
            return True
        time.sleep(0.1)
    return False


def press(app, command, what):
    """React draws a panel or notice in the next frame, so a button can take a moment."""
    wait_for(what, lambda: app.ask(command))
    print(f"ok   {what}")


def ours(bundle):
    """PIDs of processes that run the executable of this bundle."""
    found = subprocess.run(["pgrep", "-f", str(bundle / "Contents/MacOS/olkiv-trace")],
                           capture_output=True, text=True).stdout.split()
    return {int(pid) for pid in found}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--keep", action="store_true", help="keep the temporary folder")
    arguments = parser.parse_args()

    # Resolved: /var is a link to /private/var, and Tauri refuses to run an update from a
    # path with a link in it.
    folder = Path(tempfile.mkdtemp(prefix="olkiv-trace-update-")).resolve()
    home = folder / "home"
    home.mkdir()
    old = folder / "installed" / NAME
    print(f"     working in {folder}")

    build(CHECK_NEW)
    # The same command as scripts/package.sh: without the ._ files of macOS, which the
    # updater cannot unpack.
    run("tar", "--no-mac-metadata", "--no-xattrs", "-czf", str(folder / "new.app.tar.gz"),
        "-C", str(BUILT.parent), NAME, env={**os.environ, "COPYFILE_DISABLE": "1"})
    listed = run("tar", "-tzf", str(folder / "new.app.tar.gz")).split()
    check(not any("._" in Path(name).name[:2] for name in listed), "the package has no ._ files")
    build(CHECK_OLD)
    old.parent.mkdir()
    run("ditto", str(BUILT), str(old))
    before = digest(old)

    good, good_public = key_pair(folder, "good")
    other, _ = key_pair(folder, "other")
    signature = sign(good, folder / "new.app.tar.gz", CHECK_NEW)
    shutil.copy(folder / "new.app.tar.gz", folder / "other.tar.gz")
    foreign = sign(other, folder / "other.tar.gz", CHECK_NEW)
    later = folder / "later.tar.gz"
    shutil.copy(folder / "new.app.tar.gz", later)
    signed_for_new = sign(good, later, CHECK_NEW)

    server = Server(folder)
    server.down = True
    os.environ.update(
        HOME=str(home),
        CFFIXED_USER_HOME=str(home),
        OLKIV_TRACE_UPDATE_ENDPOINT=f"http://{LOOPBACK}:{server.port}/latest.json",
        OLKIV_TRACE_UPDATE_PUBKEY=good_public,
    )
    app = UpdateApp(str(old / "Contents/MacOS/olkiv-trace"))
    try:
        wait_for("the UI", app.ready.wait)

        # 1. The note, and a quiet automatic check without a connection.
        first = wait_state(app, "the settings", lambda now: now["settings"])
        check(first["settings"] == {"autoCheck": True, "introSeen": False},
              f"checks are on and the note is unseen at the first start {first['settings']}")
        check("trace.olkivlabs.io" in (first["notice"] or ""), f"the note: {first['notice']!r}")
        check(server.requests == [], "nothing was asked before the first check is due")
        if not wait_for_quietly(lambda: server.requests, FIRST_CHECK_S + 10):
            check(False, f"the automatic check reached the server {state(app)}")
        time.sleep(1)
        quiet = state(app)
        check(quiet["error"] is None and quiet["state"] == {"phase": "IDLE"},
              f"the failed automatic check stays quiet {quiet['state']} {quiet['error']}")
        path, headers = server.requests[0]
        check(path == "/latest.json", f"it asked for the manifest only: {path}")
        print(f"     request headers: {headers}")
        press(app, "update-intro", "OK of the note")
        press(app, "update-check", "Check now")
        offline = wait_state(app, "the answer", lambda now: now["error"])
        check(offline["error"]["code"] == "OFFLINE", f"by hand it says why: {offline['panelError']!r}")

        # 2. Signed with another key.
        server.down = False
        server.offer(CHECK_NEW, foreign)
        press(app, "update-check", "Check now")
        found = wait_state(app, "the offer", lambda now: now["state"]["phase"] == "AVAILABLE")
        check(found["state"]["update"]["version"] == CHECK_NEW, f"{CHECK_NEW} is offered")
        press(app, "update-install", "Install")
        refused = wait_state(app, "the refusal", lambda now: now["error"])
        check(refused["error"]["code"] == "BAD_SIGNATURE", f"another key is refused: {refused['error']}")
        check(digest(old) == before and plist(old)["CFBundleShortVersionString"] == CHECK_OLD,
              "the bundle is unchanged")

        # 3. A manifest that announces a later version than the one signed.
        server.offer("0.0.3", signed_for_new)
        press(app, "update-check", "Check now")
        wait_state(app, "the offer of 0.0.3",
                   lambda now: now["state"]["phase"] == "AVAILABLE"
                   and now["state"]["update"]["version"] == "0.0.3")
        press(app, "update-install", "Install")
        mismatch = wait_state(app, "the refusal", lambda now: now["error"])
        check(mismatch["error"]["code"] == "BAD_SIGNATURE",
              f"a version other than the signed one is refused: {mismatch['error']}")
        check(digest(old) == before, "the bundle is unchanged")

        # 4. Busy with a capture on 127.0.0.1.
        server.offer(CHECK_NEW, signature)
        press(app, "update-check", "Check now")
        wait_state(app, "the offer", lambda now: now["state"]["phase"] == "AVAILABLE"
                   and now["state"]["update"]["version"] == CHECK_NEW)
        port = loopback.free_port()
        wait_for("the capture", lambda: app.ask(f"start {port}"))
        time.sleep(1)
        press(app, "update-install", "Install")
        busy = wait_state(app, "the refusal", lambda now: now["error"])
        check(busy["error"] == {"code": "BUSY", "activity": "CAPTURE"},
              f"refused while capturing: {busy['notice']!r}")
        check(digest(old) == before, "the bundle is unchanged")
        check(app.ask("stop"), "Stop")
        time.sleep(1)

        # 5. Installed.
        press(app, "update-install", "Install")
        done = wait_state(app, "the installation",
                          lambda now: now["state"]["phase"] == "INSTALLED", 120)
        check(done["state"]["version"] == CHECK_NEW, f"installed {done['notice']!r}")
        check(plist(old)["CFBundleShortVersionString"] == CHECK_NEW and digest(old) != before,
              f"the bundle now holds {CHECK_NEW}")
        downloads = [path for path, _ in server.requests if path == "/new.app.tar.gz"]
        print(f"     package downloads: {len(downloads)}")

        # 6. Restart now. Tauri starts the bundle again with `open -n -g`, which passes on
        # the environment of this process: the temporary HOME, the endpoint on 127.0.0.1
        # and the check control. Its input is /dev/null, so the control ends it at once,
        # as it ends any check app whose script is gone. It cannot be operated from here.
        first_pid = app.process.pid
        check(app.ask("update-restart"), "Restart now")
        wait_for("the end of the old process", lambda: app.process.poll() is not None)
        check(app.process.returncode == 0, f"the old process quit cleanly ({app.process.returncode})")
        restarted = wait_for("the new process", lambda: ours(old) - {first_pid}, 10)
        [pid] = restarted
        environment = subprocess.run(["ps", "-E", "-ww", "-o", "command=", "-p", str(pid)],
                                     capture_output=True, text=True).stdout
        check(str(old / "Contents/MacOS/olkiv-trace") in environment,
              f"PID {pid} runs the bundle, which holds {CHECK_NEW}")
        check(f"HOME={home}" in environment or not environment,
              "it has the temporary HOME, so it did not touch the real one")
        wait_for("its end", lambda: not ours(old), 10)
        print("ok   it ended by itself, as the check control does without input")
        print("OK   the update was refused when it had to be, installed, and runs after the restart")
    finally:
        for pid in ours(old):
            os.kill(pid, 15)
        app.end()
        server.http.shutdown()
        if not arguments.keep:
            shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
