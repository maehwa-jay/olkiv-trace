import { act, cleanup, render, screen } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Inspector } from "../components/Inspector";
import en from "../locales/en.json";
import { startCapture } from "./api";
import { initialCapture, useCapture } from "./capture";
import type { Run } from "./capture";
import { captureBatch, receptions, relayStates } from "./contracts.samples";
import type { CaptureBatch, D1Frame, RelayStatus, Signal, StreamSnapshot } from "./contracts";
import { liveState, relayFinding } from "./live";
import { streamId } from "./packets";

vi.mock("./api", () => ({ listNics: vi.fn(), startCapture: vi.fn(), stopCapture: vi.fn() }));

// The clock is fake. The frame is the vector of the addendum, decoded by Rust.
const batch = { ...(captureBatch as CaptureBatch), gaps: [], relay: null, recording: null };
const frame = batch.packets[0]!.d1!;
const sample = batch.metrics.streams[0]!;

function stream(change: Partial<StreamSnapshot>, cameraId = 7): StreamSnapshot {
  return { ...sample, key: { ...sample.key, cameraId }, lastSeenAgeMs: 0, pose: frame, ...change };
}

function withStreams(
  streams: StreamSnapshot[],
  signal: CaptureBatch["metrics"]["reception"]["signal"] = "VALID_D1",
): CaptureBatch {
  const reception = { ...batch.metrics.reception, signal };
  return { ...batch, packets: [], metrics: { ...batch.metrics, streams, reception } };
}

const run: Run = {
  request: {
    source: { provider: "DIRECT_UDP", address: "0.0.0.0", port: 45127, interface: null },
    expectedRate: null,
  },
  sessionId: 7,
  phase: "RUNNING",
};
const focus = streamId(stream({}).key);

beforeEach(() => {
  vi.useFakeTimers();
  useCapture.setState(initialCapture);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("the six axes are those of the addendum vector", () => {
  expect(batch.packets[0]!.payloadHex).toBe(
    "D1072D0000E940000120000134A0FF72100177080000000000000000" + "1B",
  );
  expect(liveState(run, withStreams([stream({})]), focus, 0).pose).toMatchObject({
    cameraId: 7,
    xMm: 1234.5,
    yMm: -567.75,
    zMm: 1500.125,
    panDeg: 90,
    tiltDeg: -45.5,
    rollDeg: 2.25,
  } satisfies Partial<D1Frame>);
});

test("a position goes 1.5 s after its packet, however little the batches say", () => {
  const at = (lastSeenAgeMs: number, sinceBatch: number) =>
    liveState(run, withStreams([stream({ lastSeenAgeMs })]), focus, sinceBatch).pose !== null;
  expect([at(0, 1499), at(0, 1500)]).toEqual([true, false]);
  expect([at(1400, 99), at(1400, 100)]).toEqual([true, false]);
  expect(at(1500, 0)).toBe(false);
});

test("the word for the state changes together with the position", () => {
  const at = (age: number, sinceBatch: number, signal: Signal = "VALID_D1") => {
    const latest = withStreams([stream({ lastSeenAgeMs: age })], signal);
    latest.metrics.reception.lastPacketAgeMs = age;
    const { state, pose } = liveState(run, latest, focus, sinceBatch);
    return [state, pose !== null];
  };
  expect(at(1420, 79)).toEqual(["VALID_D1", true]);
  expect(at(1420, 80)).toEqual(["UDP_STOPPED", false]);
  expect(at(1420, 80, "NO_VALID_D1")[0]).toBe("UDP_STOPPED");
  // Nothing has arrived since a new start, so nothing has stopped either.
  expect(at(1420, 80, "WAITING")[0]).toBe("WAITING");
});

test("every situation has a state of its own, and only one of them shows a position", () => {
  const latest = withStreams([stream({})]);
  const state = (change: Partial<Run> | null, value = latest, since = 0) =>
    liveState(change && { ...run, ...change }, value, focus, since);
  expect(state(null)).toMatchObject({ state: "OFF", pose: null });
  expect(state({ phase: "STOPPING" })).toMatchObject({ state: "OFF", pose: null });
  expect(state({ phase: "ENDED" })).toMatchObject({ state: "OFF", pose: null });
  expect(liveState(run, null, null, 0)).toEqual({ state: "WAITING", stream: null, pose: null });
  const held = { ...latest, stats: { ...latest.stats, state: "PAUSED" } } as CaptureBatch;
  expect(state({}, held)).toMatchObject({ state: "HELD", pose: null });
  expect(state({}, latest, 1500)).toMatchObject({ state: "NO_UPDATES", pose: null });
  for (const { signal } of receptions) {
    expect(state({}, withStreams([stream({ pose: null })], signal)).state).toBe(signal);
  }
  expect(new Set(receptions.map(({ signal }) => en[`live.${signal}`])).size).toBe(4);
});

test("only the focused camera is shown, never another one in its place", () => {
  const silent = stream({ pose: null, lastSeenAgeMs: 4000 });
  const other = stream({ pose: { ...frame, cameraId: 1 } }, 1);
  const latest = withStreams([other, silent]);
  expect(liveState(run, latest, focus, 0)).toMatchObject({ state: "VALID_D1", pose: null });
  expect(liveState(run, latest, streamId(other.key), 0).pose?.cameraId).toBe(1);
  expect(liveState(run, latest, "gone", 0)).toMatchObject({ stream: null, pose: null });
});

test("the screen hides the position by its own clock when no batch follows", async () => {
  vi.mocked(startCapture).mockResolvedValueOnce(7);
  useCapture.getState().edit({ port: "45127" });
  await useCapture.getState().start();
  const deliver = vi.mocked(startCapture).mock.lastCall![1];
  render(createElement(Inspector));
  const state = () => screen.getByTestId("live-state").dataset.state;
  const x = () => screen.getByText("X / mm").nextElementSibling!.textContent;
  expect([state(), x()]).toEqual(["WAITING", "—"]);

  act(() => deliver(withStreams([stream({})])));
  expect([state(), x()]).toEqual(["VALID_D1", "1234.500"]);
  act(() => useCapture.getState().togglePause());
  act(() => vi.advanceTimersByTime(1400));
  expect([state(), x()]).toEqual(["VALID_D1", "1234.500"]);
  act(() => vi.advanceTimersByTime(100));
  expect([state(), x()]).toEqual(["NO_UPDATES", "—"]);

  // Batches go on, also behind a paused display, but without a position.
  const stopped = withStreams([stream({ pose: null, lastSeenAgeMs: 1600 })], "UDP_STOPPED");
  act(() => deliver(stopped));
  expect([state(), x()]).toEqual(["UDP_STOPPED", "—"]);
  const moved = { ...frame, xMm: -131072 };
  act(() => deliver(withStreams([stream({ pose: moved })])));
  expect([state(), x()]).toEqual(["VALID_D1", "-131072.000"]);
  expect(useCapture.getState().paused).not.toBeNull();
  act(() => deliver({ ...withStreams([stream({})]), last: true }));
  expect([state(), x()]).toEqual(["OFF", "—"]);
});

test("a relay that hands nothing on is explained", () => {
  const relay = { ...(relayStates[0] as RelayStatus), sent: 0, filtered: 0 };
  expect(relayFinding(relay)).toBeNull();
  expect(relayFinding({ ...relay, filtered: 3 })).toBe("FILTERED");
  expect(relayFinding({ ...relay, filtered: 3, sendErrors: 1 })).toBe("SEND_FAILS");
  expect(relayFinding({ ...relay, filtered: 3, sent: 1 })).toBeNull();
  const ended = { ...(relayStates[1] as RelayStatus), sent: 0, filtered: 3 };
  expect(relayFinding(ended)).toBeNull();
});
