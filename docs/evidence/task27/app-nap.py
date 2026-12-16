"""Seven signals of 10 s at 60 Hz in one launch of the app: skipped packets and late arrivals of each.

  python3 docs/evidence/task27/app-nap.py <built app with the check control>      (from the project folder)

Sends only to 127.0.0.1. macOS may slow the app (App Nap) only after some time, so one short signal does not show it.
"""

import contextlib
import importlib.util
import io
import sys
import time
from pathlib import Path

spec = importlib.util.spec_from_file_location("generator", Path("scripts/generator-check.py").resolve())
generator = importlib.util.module_from_spec(spec)
spec.loader.exec_module(generator)

receiver = generator.Receiver()
app = generator.base.App(sys.argv[1])
begun, results = time.monotonic(), []
try:
    generator.wait_for("ui", app.ready.is_set)
    for _ in range(7):
        first, at = len(receiver.got), time.monotonic() - begun
        with contextlib.redirect_stdout(io.StringIO()):
            skipped = generator.whole_run(app, receiver, "60")
        times = [packet[0] for packet in receiver.got[first:]]
        gaps = [(later - earlier) * 1000 for earlier, later in zip(times, times[1:])]
        late = sum(gap > 25 for gap in gaps)
        results.append(f"{at:.0f}s:skip{skipped},late>25ms={late},max{max(gaps):.0f}")
finally:
    app.end()
    receiver.close()
print(" | ".join(results))
