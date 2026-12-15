import { beforeEach, expect, test, vi } from "vitest";
import en from "../locales/en.json";
import ko from "../locales/ko.json";
import { planRelay, portOwners, startCapture, startRelay, stopRelay } from "./api";
import { ANY_ADDRESS, initialCapture, useCapture } from "./capture";
import type { Run } from "./capture";
import {
  captureBatch,
  portOwners as owners,
  relayErrors,
  relayPlan,
  relayStates,
} from "./contracts.samples";
import type { CaptureBatch, RelayError, RelayStatus } from "./contracts";
import { relayErrorText, relayStopText } from "./errors";
import { initialRelay, relayObstacle, siteExample, useRelay } from "./relay";

vi.mock("./api", () => ({
  listNics: vi.fn(),
  planRelay: vi.fn(),
  portOwners: vi.fn(),
  startCapture: vi.fn(),
  startRelay: vi.fn(),
  stopCapture: vi.fn(),
  stopRelay: vi.fn(),
}));

const [running, stopped] = relayStates as RelayStatus[];
const { packets: _packets, ...latest } = captureBatch as CaptureBatch;
const run: Run = {
  request: {
    source: { provider: "DIRECT_UDP", address: "192.168.1.77", port: 20000, interface: null },
    expectedRate: null,
  },
  sessionId: 7,
  phase: "RUNNING",
};
const store = () => useRelay.getState();
const shown = () => useCapture.getState().live.latest?.relay;

beforeEach(() => {
  vi.resetAllMocks();
  const live = { ...initialCapture.live, latest: { ...latest, relay: null } };
  useCapture.setState({ ...initialCapture, run, live });
  useRelay.setState(initialRelay);
  vi.mocked(planRelay).mockResolvedValue(relayPlan);
  vi.mocked(startRelay).mockResolvedValue(running!);
  vi.mocked(stopRelay).mockResolvedValue(stopped!);
});

test("nothing is filled in, and the example is loaded only on request", () => {
  expect(Object.values(initialRelay.draft)).toEqual(["", "", "", ""]);
  expect(initialCapture.draft).toMatchObject({ address: ANY_ADDRESS, port: "" });

  store().loadExample();
  expect(store()).toMatchObject({ draft: siteExample.relay, example: true });
  // A running capture keeps its settings.
  expect(useCapture.getState().draft).toEqual(initialCapture.draft);

  useCapture.setState({ run: null });
  store().loadExample();
  expect(useCapture.getState().draft).toMatchObject({
    provider: "DIRECT_UDP",
    address: "192.168.1.77",
    port: "20000",
  });
  store().edit({ destination: "2.0.0.9" });
  expect(store().draft).toEqual({ ...siteExample.relay, destination: "2.0.0.9" });
  expect(startCapture).not.toHaveBeenCalled();
  expect(planRelay).not.toHaveBeenCalled();
  expect(startRelay).not.toHaveBeenCalled();
});

test("only a running Direct UDP capture on one address can feed a relay", async () => {
  expect(relayObstacle(null)).toBe("NO_CAPTURE");
  expect(relayObstacle({ ...run, phase: "ENDED" })).toBe("NO_CAPTURE");
  expect(relayObstacle(run)).toBeNull();
  const everywhere = { ...run.request.source, address: ANY_ADDRESS };
  const anyAddress = { ...run, request: { ...run.request, source: everywhere } } as Run;
  expect(relayObstacle(anyAddress)).toBe("LISTEN_ADDRESS_REQUIRED");
  const pcap = { provider: "PCAP", interface: "en7", filter: null, promiscuous: true } as const;
  expect(relayObstacle({ ...run, request: { ...run.request, source: pcap } })).toBe(
    "PASSIVE_CAPTURE",
  );

  useCapture.setState({ run: anyAddress });
  await store().plan();
  expect(store().error).toEqual({ code: "LISTEN_ADDRESS_REQUIRED" });
  expect(planRelay).not.toHaveBeenCalled();
});

test("a plan sends nothing, and only its confirmation starts the relay", async () => {
  await store().start();
  expect(startRelay).not.toHaveBeenCalled();

  store().edit({ ...siteExample.relay, sender: " 192.168.1.3 ", destinationPort: " 20000 " });
  await store().plan();
  expect(planRelay).toHaveBeenCalledExactlyOnceWith(7, {
    sender: "192.168.1.3",
    source: "2.0.0.53",
    destination: "2.0.0.5",
    destinationPort: 20000,
  });
  expect(store().pending?.plan).toEqual(relayPlan);
  expect(startRelay).not.toHaveBeenCalled();

  await store().start();
  expect(startRelay).toHaveBeenCalledExactlyOnceWith(relayPlan.token);
  expect(store()).toMatchObject({ pending: null, busy: null, error: null });
  expect(shown()).toEqual(running);
  await store().start();
  expect(startRelay).toHaveBeenCalledTimes(1);

  await store().stop();
  expect(stopRelay).toHaveBeenCalledExactlyOnceWith(7);
  expect(shown()).toEqual(stopped);
});

test("a port that is no number is refused here", async () => {
  for (const destinationPort of ["", "x", "20000.5", "-1", "0x10", "1e3"]) {
    store().edit({ ...siteExample.relay, destinationPort });
    await store().plan();
    expect(store().error).toEqual({ code: "INVALID_PORT" });
  }
  expect(planRelay).not.toHaveBeenCalled();
});

test("an edit or the end of the capture withdraws the plan, also one on its way", async () => {
  const acts = [
    () => store().edit({ destination: "2.0.0.6" }),
    () => useCapture.setState({ run: { ...run, phase: "STOPPING" } }),
    () => useCapture.setState({ run: { ...run, sessionId: null, phase: "STARTING" } }),
  ];
  for (const act of acts) {
    useCapture.setState({ run });
    store().edit(siteExample.relay);
    await store().plan();
    expect(store().pending).not.toBeNull();
    act();
    expect(store().pending).toBeNull();

    useCapture.setState({ run });
    const asked = store().plan();
    act();
    await asked;
    expect(store()).toMatchObject({ pending: null, busy: null });
  }
  await store().start();
  expect(startRelay).not.toHaveBeenCalled();
});

test("a refusal is shown, and the relay stays off", async () => {
  store().edit(siteExample.relay);
  await store().plan();
  vi.mocked(startRelay).mockRejectedValueOnce({ code: "PLAN_EXPIRED" });
  await store().start();
  expect(store()).toMatchObject({ pending: null, busy: null, error: { code: "PLAN_EXPIRED" } });
  expect(shown()).toBeNull();
});

test("every refusal and every end has a text of its own", () => {
  const texts = (relayErrors as RelayError[]).map(relayErrorText);
  expect(new Set(texts).size).toBe(texts.length);
  const ends = (relayStates as RelayStatus[]).flatMap((status) =>
    status.state === "STOPPED" ? [relayStopText(status.reason)] : [],
  );
  expect(new Set(ends).size).toBe(5);
  for (const text of [...texts, ...ends]) expect(text).not.toMatch(/[{}]/);
});

test("no text takes a local send for a receipt", () => {
  for (const [key, text] of Object.entries({ ...en })) {
    if (/^(relay|footer\.relay)/.test(key)) expect(text).not.toMatch(/\bdelivered\b|\barrived\b/i);
  }
  expect(en["relay.receiptNote"]).toContain("does not show that the destination received it");
  expect(ko["relay.receiptNote"]).toContain("목적지가 받았다는 뜻이 아닙니다");
});

test("a port in use is asked for its holder, every other refusal is not", async () => {
  useCapture.setState({ run: null, draft: { ...initialCapture.draft, port: "20000" } });
  const inUse = { code: "BIND_FAILED", reason: "ADDRESS_IN_USE", osError: 48 };
  vi.mocked(startCapture).mockRejectedValueOnce(inUse);
  vi.mocked(portOwners).mockResolvedValue(owners);
  await useCapture.getState().start();
  expect(portOwners).toHaveBeenCalledExactlyOnceWith(20000);
  expect(useCapture.getState()).toMatchObject({ error: inUse, portOwners: owners });
  useCapture.getState().edit({ port: "20001" });
  expect(useCapture.getState().portOwners).toBeNull();

  // An answer that comes after an edit belongs to the old port.
  vi.mocked(startCapture).mockRejectedValueOnce(inUse);
  vi.mocked(portOwners).mockImplementationOnce(async () => {
    useCapture.getState().edit({ port: "20002" });
    return owners;
  });
  await useCapture.getState().start();
  expect(useCapture.getState().portOwners).toBeNull();

  vi.mocked(startCapture).mockRejectedValueOnce({ ...inUse, reason: "OTHER" });
  await useCapture.getState().start();
  expect(portOwners).toHaveBeenCalledTimes(2);
});
