import { beforeEach, expect, test, vi } from "vitest";
import en from "../locales/en.json";
import { diagnose, saveDiagnosis } from "./api";
import { initialCapture, useCapture } from "./capture";
import type { Run } from "./capture";
import {
  captureBatch,
  diagnoses,
  diagnosisEvidence,
  nextSteps,
  nicInventory,
  scanReports,
} from "./contracts.samples";
import type { Adapter, CaptureBatch, Diagnosis, Evidence, ProbeResult, ScanReport } from "./contracts";
import { initialDiagnostics, observe, useDiagnostics } from "./diagnostics";
import { evidenceText } from "./evidence";
import { initialNetwork, useNetwork } from "./network";

vi.mock("./api", () => ({ diagnose: vi.fn(), saveDiagnosis: vi.fn() }));

const batch: CaptureBatch = captureBatch;
const [en7] = nicInventory.adapters as Adapter[];
const NOW = 1_797_348_170_342;

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(diagnose).mockResolvedValue(diagnoses.nothing.diagnosis);
  useCapture.setState(initialCapture);
  useNetwork.setState(initialNetwork);
  useDiagnostics.setState(initialDiagnostics);
});

const seen = (now = NOW) =>
  observe(useCapture.getState(), useNetwork.getState(), useDiagnostics.getState(), now);

/** A run on en7 that has delivered this batch. */
function capture(change: Partial<CaptureBatch> = {}, phase: Run["phase"] = "RUNNING", id = 7) {
  const { packets, ...latest } = { ...batch, ...change };
  useCapture.setState({
    nics: { adapters: [en7!] },
    run: {
      request: {
        source: { provider: "DIRECT_UDP", address: "0.0.0.0", port: 45127, interface: "en7" },
        expectedRate: null,
      },
      sessionId: id,
      phase,
    },
    live: { latest, history: { packets, hexLength: 0, evicted: 0 }, rates: [] },
  });
}

test("nothing is reported as known before anything was chosen, asked or captured", () => {
  expect(seen()).toEqual(diagnoses.nothing.observations);
});

test("the adapter is the one of the capture, or else the selected one", () => {
  const other: Adapter = { ...en7!, bsdName: "en9", fingerprint: "ethernet/other", link: "DOWN" };
  useCapture.setState({ nics: { adapters: [en7!, other] } });
  useNetwork.setState({ selected: "ethernet/other" });
  expect(seen().adapter).toMatchObject({ state: "PRESENT", name: "en9", link: "DOWN" });
  useCapture.getState().edit({ interface: "en7" });
  expect(seen().adapter).toEqual({
    state: "PRESENT",
    name: "en7",
    link: "UP",
    speedBps: 1_000_000_000,
    ipv4: [{ address: "2.0.0.10", prefix: 24 }],
  });

  useCapture.setState({ nics: { adapters: [other] } });
  expect(seen().adapter).toEqual({ state: "ABSENT", name: "en7" });
  // An old list says nothing about the present link.
  useCapture.setState({ nicsError: { code: "INTERFACE_LIST_UNAVAILABLE" } });
  expect(seen().adapter).toEqual({ state: "UNREADABLE", name: "en7" });
});

test("only a settled answer of the target through this adapter counts as a probe", () => {
  useCapture.setState({ nics: { adapters: [en7!] } });
  const report = (result: object, name = "en7") =>
    useNetwork.setState({
      selected: en7!.fingerprint,
      target: " 2.0.0.20 ",
      report: {
        ...(scanReports as ScanReport[])[0]!,
        interface: name,
        results: [
          { address: "2.0.0.20", arp: { state: "ABSENT" }, unixMicros: (NOW - 500) * 1000, ...result } as ProbeResult,
        ],
      } as ScanReport,
    });
  const settled = { unixMicros: (NOW - 500) * 1000, ageMs: 500 };

  report({ status: "REPLIED", rttMs: 0.4 });
  expect(seen()).toMatchObject({ target: "2.0.0.20" });
  expect(seen().probe).toEqual({ outcome: { code: "REPLIED", rttMs: 0.4 }, ...settled });
  report({ status: "ARP_ONLY" });
  expect(seen().probe).toEqual({ outcome: { code: "ARP_ONLY" }, ...settled });
  report({ status: "UNKNOWN", reason: { code: "NO_REPLY" } });
  expect(seen().probe).toEqual({ outcome: { code: "NO_REPLY" }, ...settled });
  report({ status: "UNKNOWN", reason: { code: "SEND_FAILED", osError: 65 } });
  expect(seen().probe).toEqual({ outcome: { code: "SEND_FAILED", osError: 65 }, ...settled });

  for (const code of ["INTERRUPTED", "NOT_PROBED"]) {
    report({ status: "UNKNOWN", reason: { code } });
    expect(seen().probe).toBeNull();
  }
  report({ status: "REPLIED", rttMs: 0.4 }, "en9");
  expect(seen().probe).toBeNull();
  report({ status: "REPLIED", rttMs: 0.4, address: "2.0.0.21" });
  expect(seen().probe).toBeNull();
});

test("the capture is described from its last batch, with only the current streams", () => {
  const [stream] = batch.metrics.streams;
  const streams = [
    { ...stream!, validPackets: 5, checksumErrors: 1, lastSeenAgeMs: 12, activity: "ACTIVE" },
    { ...stream!, validPackets: 3, checksumErrors: 0, lastSeenAgeMs: 9000, activity: "STALE" },
  ] as CaptureBatch["metrics"]["streams"];
  capture({
    elapsedMs: 20_000,
    gaps: [{ fromMs: 1000, toMs: 4000 }],
    packets: [{ ...batch.packets[1]!, atMs: 19_990 }],
    metrics: {
      ...batch.metrics,
      streams,
      unattributedChecksumErrors: 2,
      evictedStreams: 0,
      untrackedPackets: 4,
    },
  });
  expect(seen().capture).toEqual({
    provider: "DIRECT_UDP",
    state: "RUNNING",
    listenedMs: 16_000,
    receivedPackets: 3,
    lastPacket: { kind: "INVALID_D1", ageMs: 10 },
    validPackets: 12,
    checksumErrors: 3,
    lastValidAgeMs: 12,
    streamDestinations: [streams[0]!.key.dst.address],
    relay: expect.anything(),
  });

  // The display pause holds the capture screen still, but not the diagnosis.
  useCapture.getState().togglePause();
  capture({ elapsedMs: 30_000, gaps: [] });
  expect(seen().capture).toMatchObject({ listenedMs: 30_000 });
});

test("a relay is reported with its destination, also after its end", () => {
  const relay = {
    ...batch.relay!,
    path: { ...batch.relay!.path, destination: "192.0.2.40:20000" },
    sent: 12,
  };
  capture({ relay: { ...relay, state: "RUNNING" } as CaptureBatch["relay"] });
  const facts = { destination: "192.0.2.40:20000", running: true, sent: 12 };
  expect(seen().capture?.relay).toEqual(facts);
  const stopped = { ...relay, state: "STOPPED", reason: { code: "REQUESTED" } };
  capture({ relay: stopped as CaptureBatch["relay"] });
  expect(seen().capture?.relay).toEqual({ ...facts, running: false });
  capture({ relay: null });
  expect(seen().capture?.relay).toBeNull();
});

test("a saved diagnosis holds what is known now, and a refusal shows no file", async () => {
  const { save } = useDiagnostics.getState();
  vi.mocked(saveDiagnosis).mockResolvedValueOnce("diagnosis_1.json");
  capture();
  await useDiagnostics.getState().answer(false);
  await save();
  const [name, observations] = vi.mocked(saveDiagnosis).mock.calls[0]!;
  expect(name).toMatch(/^diagnosis_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d$/);
  expect(observations.capture).toEqual(seen().capture);
  expect(observations.application?.reacts).toBe(false);
  expect(useDiagnostics.getState()).toMatchObject({ saved: "diagnosis_1.json", saving: false });

  const error = { code: "STORAGE_FULL" } as const;
  vi.mocked(saveDiagnosis).mockRejectedValueOnce(error);
  await save();
  expect(useDiagnostics.getState()).toMatchObject({ saved: null, saveError: error, saving: false });
});

test("a capture that is held, ended, failed or refused is described as such", () => {
  const stats = batch.stats;
  capture({ stats: { ...stats, state: "PAUSED" } });
  expect(seen().capture?.state).toBe("HELD");
  capture({ stats: { ...stats, state: "STOPPED" } }, "ENDED");
  expect(seen().capture?.state).toBe("ENDED");
  const failed = (error: object) =>
    capture({ stats: { ...stats, state: "FAILED", error } as CaptureBatch["stats"] }, "ENDED");
  failed({ code: "INTERFACE_NOT_FOUND", name: "en7" });
  expect(seen().capture?.state).toBe("FAILED");
  failed({ code: "PERMISSION_DENIED" });
  expect(seen().capture?.state).toBe("PERMISSION_DENIED");

  useCapture.setState({ ...initialCapture, error: { code: "PERMISSION_DENIED" } });
  expect(seen().capture).toMatchObject({ state: "PERMISSION_DENIED", receivedPackets: 0 });
  useCapture.setState({ error: { code: "INVALID_PORT" } });
  expect(seen().capture?.state).toBe("FAILED");
});

test("a stated capture point holds only for the interface and method it was stated for", async () => {
  useCapture.getState().edit({ interface: "en7" });
  await useDiagnostics.getState().statePoint("RECEIVER_HOST");
  expect(seen().capturePoint).toBe("RECEIVER_HOST");
  useCapture.getState().edit({ provider: "PCAP" });
  expect(seen().capturePoint).toBeNull();
  useCapture.getState().edit({ provider: "DIRECT_UDP", interface: "en9" });
  expect(seen().capturePoint).toBeNull();
  useCapture.getState().edit({ interface: "en7" });
  await useDiagnostics.getState().statePoint(null);
  expect(seen().capturePoint).toBeNull();
});

test("the answer of the operator holds only for the capture it was given for", async () => {
  expect(seen().application).toBeNull();
  capture();
  expect(seen().application).toBeNull();
  await useDiagnostics.getState().answer(true);
  expect(seen().application).toEqual({ reacts: true, unixMillis: expect.any(Number) });
  capture({}, "ENDED");
  expect(seen().application?.reacts).toBe(true);
  capture({}, "RUNNING", 8);
  expect(seen().application).toBeNull();

  await useDiagnostics.getState().answer(false);
  expect(seen().application?.reacts).toBe(false);
  await useDiagnostics.getState().answer(null);
  expect(seen().application).toBeNull();
});

test("only the latest evaluation counts, and a failed one leaves no old result", async () => {
  const { refresh } = useDiagnostics.getState();
  let answerFirst!: (diagnosis: Diagnosis) => void;
  vi.mocked(diagnose)
    .mockReturnValueOnce(new Promise((resolve) => (answerFirst = resolve)))
    .mockResolvedValueOnce(diagnoses.receiving.diagnosis);
  const first = refresh();
  await refresh();
  answerFirst(diagnoses.unplugged.diagnosis);
  await first;
  expect(useDiagnostics.getState().diagnosis).toEqual(diagnoses.receiving.diagnosis);

  const error = { code: "IPC_FAILED", detail: "gone" } as const;
  vi.mocked(diagnose).mockRejectedValueOnce(error);
  await refresh();
  expect(useDiagnostics.getState()).toMatchObject({ diagnosis: null, error });
});

test("every piece of evidence and every next step has a complete text in both languages", () => {
  for (const evidence of diagnosisEvidence as Evidence[]) {
    for (const locale of ["en", "ko"] as const) {
      const text = evidenceText(evidence, locale);
      expect(text).not.toMatch(/[{}]|undefined|NaN|null/);
    }
    expect(evidenceText(evidence, "ko")).toMatch(/[가-힣]/);
  }
  for (const step of nextSteps) expect(en[`step.${step}`]).toBeTruthy();
});

test("no text claims receipt by the application or packet loss from what TRACE measured", () => {
  const measured = (diagnosisEvidence as Evidence[]).filter(
    ({ code }) => !code.startsWith("OPERATOR") && code !== "HOST_IS_NOT_APPLICATION",
  );
  for (const evidence of measured) {
    expect(evidenceText(evidence)).not.toMatch(/application|lost packets|packet loss|latency/i);
  }
});
