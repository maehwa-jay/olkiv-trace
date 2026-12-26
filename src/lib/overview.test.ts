import { describe, expect, it } from "vitest";
import type { Run } from "./capture";
import type { GeneratorStatus, RelayStatus } from "./contracts";
import { generatorStates, relayStates } from "./contracts.samples";
import { runningActivities } from "./overview";
import type { ActivityInput } from "./overview";

const [relayRunning, relayStopped] = relayStates as RelayStatus[];
const [signalRunning, signalStopped] = generatorStates as GeneratorStatus[];

const idle: ActivityInput = {
  run: null,
  status: "IDLE",
  relay: null,
  signal: null,
  changing: null,
  secondary: null,
};
const run = (phase: Run["phase"]) => ({ phase }) as Run;
const names = (input: Partial<ActivityInput>) =>
  runningActivities({ ...idle, ...input }).map(({ name }) => name);

describe("running activities on the overview", () => {
  it("is empty when nothing runs", () => {
    expect(runningActivities(idle)).toEqual([]);
  });

  it("shows a capture with its status until it has ended", () => {
    for (const phase of ["STARTING", "RUNNING", "STOPPING"] as const) {
      expect(runningActivities({ ...idle, run: run(phase), status: "WAITING" })).toEqual([
        { name: "CAPTURE", status: "WAITING" },
      ]);
    }
    expect(names({ run: run("ENDED"), status: "STOPPED" })).toEqual([]);
  });

  it("shows only a relay and a signal that run", () => {
    expect(relayRunning!.state).toBe("RUNNING");
    expect(names({ relay: relayRunning! })).toEqual(["RELAY"]);
    expect(names({ relay: relayStopped! })).toEqual([]);
    expect(names({ signal: signalRunning! })).toEqual(["SIGNAL"]);
    expect(names({ signal: signalStopped! })).toEqual([]);
  });

  it("counts a change of macOS settings only while it is applied", () => {
    expect(names({ changing: "APPLYING" })).toEqual(["CHANGE"]);
    expect(names({ secondary: "APPLYING" })).toEqual(["SECONDARY"]);
    for (const busy of ["PLANNING", "DISMISSING", "FORGETTING"]) {
      expect(names({ changing: busy, secondary: busy })).toEqual([]);
    }
  });

  it("lists everything that runs at once, in a fixed order", () => {
    expect(
      names({
        run: run("RUNNING"),
        relay: relayRunning!,
        signal: signalRunning!,
        changing: "APPLYING",
        secondary: "APPLYING",
      }),
    ).toEqual(["CAPTURE", "RELAY", "SIGNAL", "CHANGE", "SECONDARY"]);
  });
});
