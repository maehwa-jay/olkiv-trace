import { afterEach, beforeEach, expect, test, vi } from "vitest";
import en from "../locales/en.json";
import ko from "../locales/ko.json";
import { generatorStatus, planGenerator, startGenerator, stopGenerator } from "./api";
import { initialCapture, useCapture } from "./capture";
import type { Run } from "./capture";
import {
  captureBatch,
  generatorErrors,
  generatorPlans,
  generatorRequests,
  generatorStates,
  relayErrors,
} from "./contracts.samples";
import type {
  CaptureBatch,
  GeneratorError,
  GeneratorPlan,
  GeneratorStatus,
  NicInventory,
} from "./contracts";
import { generatorErrorText, generatorStopText } from "./errors";
import {
  camerasInUse,
  initialGenerator,
  isTestSignal,
  sendingAddresses,
  toSignalRequest,
  useGenerator,
} from "./generator";
import type { GeneratorDraft, NumberField } from "./generator";

vi.mock("./api", () => ({
  generatorStatus: vi.fn(),
  listNics: vi.fn(),
  planGenerator: vi.fn(),
  startGenerator: vi.fn(),
  stopGenerator: vi.fn(),
}));

const plan: GeneratorPlan = generatorPlans[0]!;
const [running, stopped, completed] = generatorStates as GeneratorStatus[];
const store = () => useGenerator.getState();

const filled: GeneratorDraft = {
  source: "2.0.0.53",
  destination: " 2.0.0.5 ",
  numbers: {
    PORT: "20000",
    CAMERA_ID: "7",
    PAN: "90",
    TILT: "-45.5",
    ROLL: "+2.25",
    X: "1234.5",
    Y: "-567.75",
    Z: "1500.125",
    ZOOM: "1000",
    FOCUS: "2000",
    TRAVEL: "-20.5",
    PERIOD: "4",
    RATE: "59.94",
    SECONDS: "60",
  },
  pattern: "AXIS",
  axis: "PAN",
};
const numbers = (change: Partial<Record<NumberField, string>>) => ({
  ...filled.numbers,
  ...change,
});

beforeEach(() => {
  vi.resetAllMocks();
  vi.useFakeTimers();
  useCapture.setState(initialCapture);
  useGenerator.setState({ ...initialGenerator, draft: filled });
  vi.mocked(planGenerator).mockResolvedValue(plan);
  vi.mocked(startGenerator).mockResolvedValue(running!);
  vi.mocked(stopGenerator).mockResolvedValue(stopped!);
  vi.mocked(generatorStatus).mockResolvedValue(running!);
});
afterEach(() => {
  // Ends the questions for the state of a running signal.
  useGenerator.setState(initialGenerator);
  vi.useRealTimers();
});

test("no address is filled in, and the time is one minute", () => {
  const { source, destination, numbers } = initialGenerator.draft;
  expect([source, destination, numbers.PORT]).toEqual(["", "", ""]);
  expect(numbers.SECONDS).toBe("60");
});

test("the typed values become the request that Rust expects", () => {
  expect(toSignalRequest(filled)).toEqual(generatorRequests[0]);
  expect(toSignalRequest({ ...filled, pattern: "FIXED" })).toEqual(generatorRequests[1]);
  const zoom = { ...filled, pattern: "ZOOM_FOCUS", numbers: numbers({ TRAVEL: "4000", PERIOD: "2.5" }) };
  expect(toSignalRequest(zoom as GeneratorDraft)).toEqual(generatorRequests[2]);
});

test("what is no number is refused, also where 0 or another number could be read", () => {
  const fields: [NumberField, string][] = [
    ["PORT", ""],
    ["CAMERA_ID", "1.5"],
    ["PAN", "1e2"],
    ["TILT", "0x10"],
    ["X", "1,5"],
    ["ZOOM", "NaN"],
    ["TRAVEL", " "],
    ["PERIOD", "Infinity"],
    ["RATE", "59.94.1"],
    ["SECONDS", "6 0"],
  ];
  for (const [field, text] of fields) {
    const draft = { ...filled, numbers: numbers({ [field]: text }) };
    expect(toSignalRequest(draft), field).toEqual({ code: "NOT_A_NUMBER", field });
  }
  // Fields of another pattern are not asked for.
  const fixed = { ...filled, pattern: "FIXED", numbers: numbers({ TRAVEL: "", PERIOD: "x" }) };
  expect(toSignalRequest(fixed as GeneratorDraft)).toEqual(generatorRequests[1]);
});

test("nothing starts without a plan and the statement of the user", async () => {
  await store().start();
  await store().plan();
  expect(store().pending?.plan).toBe(plan);
  await store().start();
  expect(startGenerator).not.toHaveBeenCalled();

  store().confirm(true);
  await store().start();
  expect(vi.mocked(startGenerator).mock.calls).toEqual([[plan.token]]);
  expect(store()).toMatchObject({ pending: null, confirmed: false, status: running });
  // The token is used up.
  await store().start();
  expect(startGenerator).toHaveBeenCalledTimes(1);
});

test("each edit takes the plan and the statement away", async () => {
  const edits = [
    () => store().edit({ destination: "2.0.0.6" }),
    () => store().edit({ source: "127.0.0.1" }),
    () => store().editNumber("PORT", "20001"),
    () => store().discard(),
  ];
  for (const edit of edits) {
    await store().plan();
    store().confirm(true);
    edit();
    expect(store()).toMatchObject({ pending: null, confirmed: false });
    await store().start();
  }
  expect(startGenerator).not.toHaveBeenCalled();
});

test("a plan for settings that were edited meanwhile is ignored", async () => {
  let answer!: (value: typeof plan) => void;
  vi.mocked(planGenerator).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  const asked = store().plan();
  store().editNumber("PORT", "20001");
  answer(plan);
  await asked;
  expect(store()).toMatchObject({ pending: null, busy: null });
});

test("a refusal is kept, and the same token is not tried again", async () => {
  vi.mocked(startGenerator).mockRejectedValueOnce({ code: "RELAY_RUNNING" });
  await store().plan();
  store().confirm(true);
  await store().start();
  expect(store()).toMatchObject({ error: { code: "RELAY_RUNNING" }, pending: null, busy: null });
  vi.mocked(planGenerator).mockRejectedValueOnce({ code: "OUTSIDE_SUBNET" });
  await store().plan();
  expect(store()).toMatchObject({ error: { code: "OUTSIDE_SUBNET" }, pending: null });
});

test("the state is followed until the end and not afterwards", async () => {
  await store().plan();
  store().confirm(true);
  await store().start();
  vi.mocked(generatorStatus).mockResolvedValueOnce({ ...running!, sent: 900 });
  await vi.advanceTimersByTimeAsync(500);
  expect(store().status?.sent).toBe(900);
  // A question that fails does not hide a signal that may still be sent.
  vi.mocked(generatorStatus).mockRejectedValueOnce({ code: "IPC_FAILED", detail: "" });
  await vi.advanceTimersByTimeAsync(500);
  expect(store().status?.state).toBe("RUNNING");
  vi.mocked(generatorStatus).mockResolvedValueOnce(completed!);
  await vi.advanceTimersByTimeAsync(500);
  expect(store().status).toBe(completed);
  const asked = vi.mocked(generatorStatus).mock.calls.length;
  await vi.advanceTimersByTimeAsync(5000);
  expect(generatorStatus).toHaveBeenCalledTimes(asked);
  expect(startGenerator).toHaveBeenCalledTimes(1);
});

test("an older answer does not bring a stopped signal back", async () => {
  await store().plan();
  store().confirm(true);
  await store().start();
  let answer!: (value: GeneratorStatus) => void;
  vi.mocked(generatorStatus).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  await vi.advanceTimersByTimeAsync(500);
  await store().stop();
  expect(store().status).toBe(stopped);
  answer(running!);
  await vi.advanceTimersByTimeAsync(1000);
  expect(store().status).toBe(stopped);
});

test("only packets of a run of this Mac are marked", () => {
  const runs = [
    { source: "127.0.0.1:50123", fromMicros: 10_000_000, toMicros: 20_000_000 },
    { source: "127.0.0.1:50124", fromMicros: 30_000_000, toMicros: null },
  ];
  expect(isTestSignal(runs, "127.0.0.1:50123", 10_000_000)).toBe(true);
  expect(isTestSignal(runs, "127.0.0.1:50123", 21_000_000)).toBe(true);
  expect(isTestSignal(runs, "127.0.0.1:50123", 21_000_001)).toBe(false);
  expect(isTestSignal(runs, "127.0.0.1:50123", 9_999_999)).toBe(false);
  expect(isTestSignal(runs, "127.0.0.1:50124", 90_000_000)).toBe(true);
  expect(isTestSignal(runs, "127.0.0.2:50124", 90_000_000)).toBe(false);
  expect(isTestSignal([], "127.0.0.1:50123", 15_000_000)).toBe(false);
});

test("another sender with the same camera ID is named, the own signal is not", () => {
  const { packets: _, ...latest } = captureBatch as CaptureBatch;
  const { key } = latest.metrics.streams[0]!;
  const run = { phase: "RUNNING", sessionId: 7 } as Run;
  const own = [{ source: key.src, fromMicros: 0, toMicros: null }];
  expect(camerasInUse(run, latest, [], key.cameraId)).toEqual([key.src]);
  expect(camerasInUse(run, latest, own, key.cameraId)).toEqual([]);
  expect(camerasInUse(run, latest, [], 200)).toEqual([]);
  expect(camerasInUse({ ...run, phase: "ENDED" }, latest, [], key.cameraId)).toEqual([]);
  expect(camerasInUse(null, null, [], key.cameraId)).toEqual([]);
});

test("only present Ethernet and Wi-Fi adapters are offered", () => {
  const entry = { present: true, kind: "ETHERNET", ipv4: [{ address: "2.0.0.53", prefix: 24 }] };
  const adapters = [entry, { ...entry, present: false }, { ...entry, kind: "VPN" }];
  const nics = { adapters } as unknown as NicInventory;
  expect(sendingAddresses(nics).map(({ address }) => address)).toEqual(["2.0.0.53"]);
  expect(sendingAddresses(null)).toEqual([]);
});

test("every refusal and every end has a text in both languages", () => {
  expect(Object.keys(ko)).toEqual(Object.keys(en));
  const errors = [...generatorErrors, ...relayErrors] as GeneratorError[];
  for (const error of errors) {
    expect(generatorErrorText(error), error.code).not.toMatch(/^\w+(\.\w+)+$|\{\w+\}/);
  }
  const reasons = (generatorStates as GeneratorStatus[]).flatMap((status) =>
    status.state === "STOPPED" ? [status.reason] : [],
  );
  expect(reasons).toHaveLength(8);
  for (const reason of reasons) {
    expect(generatorStopText(reason), reason.code).not.toMatch(/^\w+(\.\w+)+$|\{\w+\}/);
  }
});
