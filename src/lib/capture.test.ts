import { beforeEach, expect, test, vi } from "vitest";
import { startCapture, stopCapture } from "./api";
import {
  ANY_ADDRESS,
  captureStatus,
  initialCapture,
  toRequest,
  useCapture,
  usesAdapter,
} from "./capture";
import type { RateSample, Run } from "./capture";
import { rateLines, rateScale } from "./chart";
import { captureBatch, captureErrors, inventoryErrors, recordingErrors, sessionErrors } from "./contracts.samples";
import type { CaptureBatch, CaptureRequest } from "./contracts";
import { errorText } from "./errors";
import { fitWidths } from "./layout";
import { MAX_HISTORY_HEX, MAX_HISTORY_PACKETS, addPackets, emptyHistory } from "./packets";

vi.mock("./api", () => ({ listNics: vi.fn(), startCapture: vi.fn(), stopCapture: vi.fn() }));

const draft = { ...initialCapture.draft, port: "45127" };
const batch: CaptureBatch = captureBatch;

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(stopCapture).mockResolvedValue(batch.stats);
  useCapture.setState({ ...initialCapture, draft });
});

/** Starts a capture and returns the function that delivers its batches. */
async function start(sessionId = 7) {
  vi.mocked(startCapture).mockResolvedValueOnce(sessionId);
  await useCapture.getState().start();
  return vi.mocked(startCapture).mock.lastCall![1];
}

test("settings become a request, and what cannot be sent is refused", () => {
  expect(toRequest({ ...draft, port: " 6301 ", expectedRate: "59.94" })).toEqual({
    source: { provider: "DIRECT_UDP", address: ANY_ADDRESS, port: 6301, interface: null },
    expectedRate: 59.94,
  });
  expect(toRequest({ ...draft, provider: "PCAP", interface: "en7" })).toEqual({
    source: { provider: "PCAP", interface: "en7", filter: "udp port 45127", promiscuous: true },
    expectedRate: null,
  });
  for (const port of ["", "0", "65536", "1.5", "-1", "1e3", "abc"]) {
    expect(toRequest({ ...draft, port })).toEqual({ code: "INVALID_PORT" });
  }
  for (const port of ["0", "65536", "or tcp"]) {
    expect(toRequest({ ...draft, provider: "PCAP", port })).toEqual({ code: "INVALID_PORT" });
  }
  expect(toRequest({ ...draft, expectedRate: "fast" })).toEqual({
    code: "INVALID_EXPECTED_RATE",
  });
});

test("batches of a replaced capture are ignored", async () => {
  const old = await start(1);
  old({ ...batch, last: true, stats: { ...batch.stats, state: "STOPPED" } });
  expect(useCapture.getState().run?.phase).toBe("ENDED");
  const deliver = await start(2);
  old(batch);
  expect(useCapture.getState().live.latest).toBeNull();
  deliver(batch);
  expect(useCapture.getState().live.history.packets).toHaveLength(batch.packets.length);
});

test("a capture that fails before its ID is known is ended and released", async () => {
  vi.mocked(startCapture).mockImplementationOnce(async (_request, onBatch) => {
    const error = { code: "INTERFACE_DOWN", name: "en7" } as const;
    onBatch({ ...batch, last: true, stats: { ...batch.stats, state: "FAILED", error } });
    return 7;
  });
  await useCapture.getState().start();
  expect(useCapture.getState().run?.phase).toBe("ENDED");
  expect(stopCapture).toHaveBeenCalledExactlyOnceWith(batch.stats.sessionId);
});

test("a stop that did not get through leaves the capture running", async () => {
  await start();
  const error = { code: "IPC_FAILED", detail: "gone" } as const;
  vi.mocked(stopCapture).mockRejectedValueOnce(error);
  await useCapture.getState().stop();
  expect(useCapture.getState()).toMatchObject({ run: { phase: "RUNNING" }, error });

  vi.mocked(stopCapture).mockRejectedValueOnce({ code: "SESSION_NOT_FOUND", sessionId: 7 });
  await useCapture.getState().stop();
  expect(useCapture.getState().run?.phase).toBe("ENDED");
});

test("a new capture starts empty and is not started twice", async () => {
  const deliver = await start();
  deliver(batch);
  useCapture.getState().select(batch.packets[0]!);
  useCapture.getState().togglePause();
  await useCapture.getState().start();
  expect(startCapture).toHaveBeenCalledTimes(1);

  await useCapture.getState().stop();
  await start();
  expect(useCapture.getState()).toMatchObject({
    live: { latest: null, history: emptyHistory, rates: [] },
    paused: null,
    selected: null,
    focusedStream: null,
  });
});

test("rates are kept twice a second for five minutes", async () => {
  const deliver = await start();
  for (let elapsedMs = 100; elapsedMs <= 400_000; elapsedMs += 100) {
    deliver({ ...batch, packets: [], elapsedMs });
  }
  const { rates } = useCapture.getState().live;
  expect(rates.length).toBe(601);
  expect(rates.at(-1)!.atMs - rates[0]!.atMs).toBe(300_000);
});

test("the history is limited by packets and by payload size", () => {
  const packet = batch.packets[0]!;
  const many = addPackets(emptyHistory, Array(MAX_HISTORY_PACKETS).fill(packet));
  expect(many.evicted).toBe(0);
  const next = { ...packet, seq: 99 };
  const full = addPackets(many, [next]);
  expect(full.packets).toHaveLength(MAX_HISTORY_PACKETS);
  expect(full.packets.at(-1)).toBe(next);
  expect(full.evicted).toBe(1);
  expect(addPackets(full, [next, next]).evicted).toBe(3);

  const large = { ...packet, payloadHex: "0".repeat(MAX_HISTORY_HEX / 4) };
  const heavy = addPackets(emptyHistory, Array(6).fill(large));
  expect([heavy.packets.length, heavy.evicted, heavy.hexLength]).toEqual([4, 2, MAX_HISTORY_HEX]);
});

test("missing rates break the line instead of being drawn", () => {
  const sample = (atMs: number, pps?: number | null): RateSample => ({
    atMs,
    pps: pps === undefined ? {} : { a: pps },
  });
  const samples = [
    sample(0, 50),
    sample(500, 51),
    sample(1000, null),
    sample(1500, 52),
    sample(2000),
    sample(2500, 0),
    sample(9000, 53),
  ];
  const values = (from: number) =>
    rateLines(samples, "a", from).map((line) => line.map(({ pps }) => pps));
  expect(values(0)).toEqual([[50, 51], [52], [0], [53]]);
  expect(values(1500)).toEqual([[52], [0], [53]]);
  expect(rateLines(samples, "b", 0)).toEqual([]);
});

test("the rate scale has five round steps above the highest value", () => {
  expect(rateScale(59.94)).toEqual({ step: 15, max: 75 });
  expect(rateScale(0).max).toBeGreaterThan(0);
  for (const highest of [0.4, 1, 24, 29.97, 50, 120, 999, 10_000]) {
    const { step, max } = rateScale(highest);
    expect(max).toBeGreaterThan(highest);
    expect(max).toBeLessThan(Math.max(highest, 1) * 2.2);
    expect(max).toBeCloseTo(step * 5);
  }
});

test("panels fit the window", () => {
  expect(fitWidths({ sidebar: 206, inspector: 318 }, 1440)).toEqual({
    sidebar: 206,
    inspector: 318,
  });
  expect(fitWidths({ sidebar: 9, inspector: 9999 }, 1920)).toEqual({
    sidebar: 180,
    inspector: 480,
  });
  expect(fitWidths({ sidebar: 320, inspector: 480 }, 1120)).toEqual({
    sidebar: 180,
    inspector: 300,
  });
});

test("a change of an adapter holds only the captures that use it", () => {
  const run = (source: Partial<CaptureRequest["source"]>): Run => ({
    request: {
      source: { provider: "DIRECT_UDP", address: "0.0.0.0", port: 1, interface: null, ...source },
      expectedRate: null,
    } as CaptureRequest,
    sessionId: 1,
    phase: "RUNNING",
  });
  expect(usesAdapter(null, "en7")).toBe(false);
  expect(usesAdapter(run({}), "en7")).toBe(true);
  expect(usesAdapter(run({ interface: "en7" }), "en7")).toBe(true);
  expect(usesAdapter(run({ interface: "en0" }), "en7")).toBe(false);
  expect(usesAdapter(run({ address: "127.0.0.1" }), "en7")).toBe(false);
  expect(usesAdapter({ ...run({}), phase: "ENDED" }, "en7")).toBe(false);
});

test("a held capture is neither running nor disconnected", () => {
  const { packets: _, ...latest } = batch;
  const request = { source: { provider: "PCAP", interface: "en9" } } as unknown as CaptureRequest;
  const input = {
    run: { request, sessionId: 7, phase: "RUNNING" } as Run,
    error: null,
    nics: { adapters: [] },
    nicsError: null,
  };
  const stats = { ...latest.stats, state: "PAUSED" } as typeof latest.stats;
  expect(captureStatus({ ...input, latest: { ...latest, stats } })).toBe("HELD");
  expect(captureStatus({ ...input, latest })).toBe("DISCONNECTED");
});

test("every error has a complete sentence", () => {
  for (const error of [
    ...captureErrors,
    ...sessionErrors,
    ...inventoryErrors,
    ...recordingErrors,
  ]) {
    expect(errorText(error)).toMatch(/^[A-Za-z][^{}]*[^{}\s]$/);
  }
  expect(errorText({ code: "SOCKET_FAILED", osError: null })).toContain("OS error unknown");
});
