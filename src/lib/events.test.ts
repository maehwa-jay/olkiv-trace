import { beforeEach, expect, test, vi } from "vitest";
import { startCapture } from "./api";
import { initialCapture, useCapture } from "./capture";
import { captureBatch } from "./contracts.samples";
import type { CaptureBatch, PingSample, PortResult, TraceEvent } from "./contracts";
import {
  D1_ERROR_INTERVAL_MS,
  MAX_EVENTS,
  detect,
  eventKinds,
  eventLog,
  freshMemory,
  initialEvents,
  kindOf,
  startEventLog,
  useEvents,
} from "./events";
import type { Facts } from "./events";
import { initialReach, useReach } from "./reach";

vi.mock("./api", () => ({ listNics: vi.fn(), startCapture: vi.fn(), stopCapture: vi.fn() }));

// Addendum V8. Addresses are from the ranges reserved for documentation.

const idle: Facts = {
  status: "IDLE",
  provider: "DIRECT_UDP",
  interface: "en8",
  receivedPackets: 0,
  checksumErrors: 0,
  failure: null,
  refused: false,
  ping: null,
  tcp: null,
};

/** Feeds the facts one after the other and returns the codes of each step. */
function walk(steps: Partial<Facts>[], times?: number[]) {
  let prev: Facts | null = null;
  let memory = freshMemory;
  let facts = idle;
  return steps.map((step, index) => {
    facts = { ...facts, ...step };
    const found = detect(prev, facts, memory, times?.[index] ?? index * 1000);
    prev = facts;
    memory = found.memory;
    return found.events;
  });
}

const codes = (events: TraceEvent[][]) => events.map((step) => step.map((event) => event.code));

beforeEach(() => {
  vi.resetAllMocks();
  useEvents.setState(initialEvents);
  useCapture.setState(initialCapture);
  useReach.setState(initialReach);
});

test("the first look logs nothing, whatever the state", () => {
  expect(detect(null, { ...idle, status: "STALE", receivedPackets: 9 }, freshMemory, 0)).toEqual({
    events: [],
    memory: freshMemory,
  });
});

test("a capture is logged from its start to its end, each change once", () => {
  const steps = walk([
    {},
    { status: "STARTING" },
    { status: "WAITING" },
    { status: "WAITING" },
    { status: "CAPTURING", receivedPackets: 3 },
    { status: "CAPTURING", receivedPackets: 300 },
    { status: "STALE", receivedPackets: 300 },
    { status: "STALE", receivedPackets: 300 },
    { status: "CAPTURING", receivedPackets: 301 },
    { status: "STOPPED" },
    { status: "STOPPED" },
  ]);
  expect(codes(steps)).toEqual([
    [],
    ["CAPTURE_STARTED"],
    [],
    [],
    ["UDP_FIRST", "VALID_D1"],
    [],
    ["UDP_STOPPED"],
    [],
    ["VALID_D1"],
    ["CAPTURE_STOPPED"],
    [],
  ]);
  expect(steps[1]![0]).toEqual({ code: "CAPTURE_STARTED", provider: "DIRECT_UDP", interface: "en8" });
});

test("UDP without valid D1, and the first packet while the state stays", () => {
  const steps = walk([
    { status: "WAITING" },
    { status: "WAITING", receivedPackets: 0 },
    { status: "NO_VALID_D1", receivedPackets: 2 },
    { status: "NO_VALID_D1", receivedPackets: 9 },
  ]);
  expect(codes(steps)).toEqual([[], [], ["UDP_FIRST", "NO_VALID_D1"], []]);
  // Packets that come while the status does not change are still a first packet.
  expect(codes(walk([{ status: "STALE" }, { status: "STALE", receivedPackets: 1 }]))).toEqual([
    [],
    ["UDP_FIRST"],
  ]);
});

test("an adapter that goes and comes back, and a hold for a settings change", () => {
  const steps = walk([
    { status: "CAPTURING", receivedPackets: 10 },
    { status: "DISCONNECTED" },
    { status: "DISCONNECTED" },
    { status: "STALE" },
    { status: "HELD" },
    { status: "CAPTURING" },
  ]);
  expect(codes(steps)).toEqual([
    [],
    ["ADAPTER_LOST"],
    [],
    ["ADAPTER_BACK", "UDP_STOPPED"],
    ["CAPTURE_HELD"],
    ["CAPTURE_RESUMED", "VALID_D1"],
  ]);
  expect(steps[1]).toEqual([{ code: "ADAPTER_LOST", name: "en8" }]);
  expect(walk([{ interface: null }, { status: "DISCONNECTED" }])[1]).toEqual([
    { code: "ADAPTER_LOST", name: "unknown" },
  ]);
});

test("refusals and failures are errors with their code", () => {
  const steps = walk([
    {},
    { status: "PERMISSION_DENIED", refused: true, failure: "PERMISSION_DENIED" },
    { status: "FAILED", refused: true, failure: "BIND_FAILED" },
    { status: "FAILED", refused: true, failure: "BIND_FAILED" },
    { status: "STARTING", refused: false, failure: null },
    { status: "FAILED", failure: "WORKER_FAILED" },
  ]);
  expect(steps).toEqual([
    [],
    [{ code: "PERMISSION_DENIED" }],
    [{ code: "START_REFUSED", error: "BIND_FAILED" }],
    [],
    [{ code: "CAPTURE_STARTED", provider: "DIRECT_UDP", interface: "en8" }],
    [{ code: "CAPTURE_FAILED", error: "WORKER_FAILED" }],
  ]);
});

test("checksum errors are logged with their total, at most once in ten seconds", () => {
  const second = 1000;
  const steps = walk(
    [
      { status: "CAPTURING", receivedPackets: 5 },
      { checksumErrors: 1 },
      { checksumErrors: 2 },
      { checksumErrors: 7 },
      { checksumErrors: 7 },
      { checksumErrors: 8 },
      // A new capture counts from zero and logs its first error at once.
      { status: "STARTING", checksumErrors: 0, receivedPackets: 0 },
      { status: "CAPTURING", checksumErrors: 1, receivedPackets: 4 },
    ],
    [0, 1, 2, 5, 10.5, 11.5, 12, 13].map((s) => s * second),
  );
  expect(steps.map((step) => step.filter((event) => event.code === "D1_ERRORS"))).toEqual([
    [],
    [{ code: "D1_ERRORS", count: 1 }],
    [],
    [],
    [],
    [{ code: "D1_ERRORS", count: 8 }],
    [],
    [{ code: "D1_ERRORS", count: 1 }],
  ]);
  expect(D1_ERROR_INTERVAL_MS).toBe(10 * second);
});

test("a continuous ping is logged when its answer changes, not for each reply", () => {
  const sample = (status: PingSample["status"], atMs: number): PingSample =>
    (status === "REPLIED"
      ? { status, rttMs: 0.5, atMs, unixMicros: atMs * 1000 }
      : status === "SEND_FAILED"
        ? { status, osError: 65, atMs, unixMicros: atMs * 1000 }
        : { status, atMs, unixMicros: atMs * 1000 }) as PingSample;
  const ping = (scanId: number, statuses: PingSample["status"][]) => ({
    ping: {
      scanId,
      address: "192.0.2.5",
      samples: statuses.map((status, index) => sample(status, index * 1000)),
    },
  });
  const steps = walk([
    ping(1, []),
    ping(1, ["REPLIED"]),
    ping(1, ["REPLIED", "REPLIED", "REPLIED"]),
    ping(1, ["REPLIED", "REPLIED", "REPLIED", "NO_REPLY", "NO_REPLY"]),
    ping(1, ["REPLIED", "REPLIED", "REPLIED", "NO_REPLY", "NO_REPLY", "INTERRUPTED"]),
    ping(1, ["REPLIED", "REPLIED", "REPLIED", "NO_REPLY", "NO_REPLY", "INTERRUPTED", "SEND_FAILED"]),
    // A new ping starts its own record.
    ping(2, ["NO_REPLY"]),
  ]);
  expect(steps).toEqual([
    [],
    [{ code: "PING_REPLIED", address: "192.0.2.5", rttMs: 0.5 }],
    [],
    [{ code: "PING_NO_REPLY", address: "192.0.2.5" }],
    [],
    [{ code: "PING_SEND_FAILED", address: "192.0.2.5", osError: 65 }],
    [{ code: "PING_NO_REPLY", address: "192.0.2.5" }],
  ]);
});

test("each settled TCP port is logged once, also on a custom port", () => {
  const result = (port: number, status: PortResult["status"]) =>
    ({ port, status, unixMicros: 1, osError: null }) as PortResult;
  const tcp = (scanId: number, results: PortResult[]) => ({
    tcp: { scanId, address: "192.0.2.5", results },
  });
  const open = result(2222, "OPEN");
  const steps = walk([
    tcp(1, []),
    tcp(1, [open]),
    tcp(1, [open, result(22, "REFUSED"), result(23, "NOT_CHECKED")]),
    tcp(1, [open, result(22, "REFUSED"), result(23, "NOT_CHECKED")]),
    tcp(2, [result(2222, "TIMED_OUT")]),
  ]);
  expect(steps).toEqual([
    [],
    [{ code: "TCP_PORT", address: "192.0.2.5", port: 2222, outcome: "OPEN" }],
    [{ code: "TCP_PORT", address: "192.0.2.5", port: 22, outcome: "REFUSED" }],
    [],
    [{ code: "TCP_PORT", address: "192.0.2.5", port: 2222, outcome: "TIMED_OUT" }],
  ]);
});

test("every event has one of the four kinds", () => {
  expect(new Set(Object.values(kindOf))).toEqual(new Set(eventKinds));
  expect(kindOf.ADAPTER_LOST).toBe("CONNECTION");
  expect(kindOf.UDP_STOPPED).toBe("RECEPTION");
  expect(kindOf.PING_NO_REPLY).toBe("REPLY");
  expect(kindOf.CAPTURE_FAILED).toBe("ERROR");
});

test("the log keeps the newest 500, counts the rest, and can be cleared", () => {
  const { record } = useEvents.getState();
  for (let n = 0; n < MAX_EVENTS + 20; n += 1) record([{ code: "D1_ERRORS", count: n }], n);
  const { entries, dropped } = useEvents.getState();
  expect(entries).toHaveLength(MAX_EVENTS);
  expect(dropped).toBe(20);
  expect(entries[0]).toEqual({ unixMillis: 20, event: { code: "D1_ERRORS", count: 20 } });
  expect(eventLog()).toEqual({ entries, dropped: 20 });

  useEvents.getState().toggle("REPLY");
  expect(useEvents.getState().shown).toEqual(["CONNECTION", "RECEPTION", "ERROR"]);
  useEvents.getState().toggle("REPLY");
  expect(useEvents.getState().shown).toHaveLength(4);

  useEvents.getState().clear();
  expect(eventLog()).toEqual({ entries: [], dropped: 0 });
  // Several events of one change go in at once.
  record([{ code: "UDP_FIRST" }, { code: "VALID_D1" }], 5);
  expect(useEvents.getState().entries.map(({ event }) => event.code)).toEqual([
    "UDP_FIRST",
    "VALID_D1",
  ]);
});

test("the log follows the real stores of the capture and of the checks", async () => {
  let now = 1_000;
  const stop = startEventLog(() => now);
  vi.mocked(startCapture).mockResolvedValueOnce(7);
  useCapture.setState({ draft: { ...initialCapture.draft, port: "45127", interface: "" } });
  await useCapture.getState().start();
  const deliver = vi.mocked(startCapture).mock.lastCall![1];
  now = 2_000;
  const batch: CaptureBatch = captureBatch;
  deliver(batch);
  now = 3_000;
  useReach.setState({
    tcp: {
      state: "COMPLETED",
      scanId: 4,
      interface: "en8",
      address: "192.0.2.5",
      ports: [2222],
      results: [{ status: "OPEN", port: 2222, unixMicros: 1 }],
    },
  });
  stop();
  useReach.setState({ tcp: null });

  const logged = useEvents.getState().entries;
  expect(logged.map(({ event }) => event.code)).toEqual([
    "CAPTURE_STARTED",
    "UDP_FIRST",
    "VALID_D1",
    // The sample batch holds checksum errors.
    "D1_ERRORS",
    "TCP_PORT",
  ]);
  expect(logged[0]).toEqual({
    unixMillis: 1_000,
    event: { code: "CAPTURE_STARTED", provider: "DIRECT_UDP", interface: null },
  });
  expect(logged.at(-1)!.unixMillis).toBe(3_000);
  // Nothing was sent for it: no command but the start of the capture itself.
  expect(vi.mocked(startCapture)).toHaveBeenCalledTimes(1);
});
