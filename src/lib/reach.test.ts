import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { replyRuns } from "../components/PingChart";
import { adapterId } from "./adapters";
import {
  cancelScan,
  offerPing,
  offerScan,
  offerTcpCheck,
  pingReport,
  startScan,
  tcpReport,
} from "./api";
import { initialCapture, useCapture } from "./capture";
import {
  nicInventory,
  pingOffer,
  pingReports,
  scanErrors,
  scanOffer,
  tcpOffer,
  tcpReports,
} from "./contracts.samples";
import type { NicInventory, PingOffer, PingReport, TcpReport } from "./contracts";
import { reachErrorText } from "./errors";
import { initialNetwork, useNetwork } from "./network";
import { initialReach, parsePorts, pingCounts, useReach } from "./reach";

vi.mock("./api", () => ({
  cancelScan: vi.fn(),
  offerPing: vi.fn(),
  offerScan: vi.fn(),
  offerTcpCheck: vi.fn(),
  pingReport: vi.fn(),
  scanReport: vi.fn(),
  startScan: vi.fn(),
  tcpReport: vi.fn(),
}));

const nics: NicInventory = nicInventory;
const [running, cancelled] = pingReports as PingReport[];
const [tcpRunning, tcpEnded] = tcpReports as TcpReport[];
const reach = () => useReach.getState();

beforeEach(() => {
  vi.resetAllMocks();
  vi.useFakeTimers();
  useCapture.setState({ ...initialCapture, nics });
  const selected = adapterId(nics.adapters[0]!);
  useNetwork.setState({ ...initialNetwork, selected, target: " 2.0.0.5 ", range: "2.0.0.0/30" });
  useReach.setState({ ...initialReach, ports: "80, 22" });
});
afterEach(() => vi.useRealTimers());

async function startPing() {
  vi.mocked(offerPing).mockResolvedValueOnce(pingOffer);
  vi.mocked(startScan).mockResolvedValueOnce(running!.scanId);
  await reach().check("PING");
  await reach().approve();
}

test("a check asks for exactly what was typed and starts nothing", async () => {
  vi.mocked(offerPing).mockResolvedValueOnce(pingOffer);
  await reach().check("PING");
  expect(offerPing).toHaveBeenCalledExactlyOnceWith({ interface: "en7", address: "2.0.0.5" });
  expect(reach().pending).toMatchObject({ kind: "PING", offer: pingOffer });
  vi.mocked(offerTcpCheck).mockResolvedValueOnce(tcpOffer);
  await reach().check("TCP");
  const wanted = { interface: "en7", address: "2.0.0.5", ports: [80, 22] };
  expect(offerTcpCheck).toHaveBeenCalledExactlyOnceWith(wanted);
  expect(reach().pending).toMatchObject({ kind: "TCP", offer: tcpOffer });
  await vi.advanceTimersByTimeAsync(120_000);
  expect(startScan).not.toHaveBeenCalled();
});

test("one approval starts once, and none starts nothing", async () => {
  await reach().approve();
  expect(startScan).not.toHaveBeenCalled();
  vi.mocked(offerTcpCheck).mockResolvedValueOnce(tcpOffer);
  vi.mocked(startScan).mockResolvedValue(1);
  await reach().check("TCP");
  await Promise.all([reach().approve(), reach().approve()]);
  expect(startScan).toHaveBeenCalledExactlyOnceWith(tcpOffer.token);
});

test("an edit, another adapter or another check takes the approval away", async () => {
  const selected = adapterId(nics.adapters[0]!);
  for (const change of [
    () => useNetwork.getState().edit({ target: "2.0.0.6" }),
    () => useNetwork.getState().select("another"),
    () => reach().editPorts("23"),
    () => reach().discard(),
  ]) {
    useNetwork.setState({ selected, target: "2.0.0.5" });
    vi.mocked(offerPing).mockResolvedValueOnce(pingOffer);
    await reach().check("PING");
    expect(reach().pending).not.toBeNull();
    change();
    expect(reach().pending).toBeNull();

    // The same while the answer is still on its way.
    useNetwork.setState({ selected, target: "2.0.0.5" });
    let answer = (_: PingOffer) => {};
    vi.mocked(offerPing).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const checked = reach().check("PING");
    change();
    answer(pingOffer);
    await checked;
    expect(reach()).toMatchObject({ pending: null, busy: null });
  }

  // Rust keeps one offer, so the screens show at most one too.
  useNetwork.setState({ selected, target: "2.0.0.5" });
  vi.mocked(offerPing).mockResolvedValue(pingOffer);
  vi.mocked(offerScan).mockResolvedValue(scanOffer);
  await reach().check("PING");
  await useNetwork.getState().check("SCAN");
  expect(reach().pending).toBeNull();
  expect(useNetwork.getState().pending).not.toBeNull();
  await reach().check("PING");
  expect(reach().pending).not.toBeNull();
  expect(useNetwork.getState().pending).toBeNull();
});

test("a ping is followed, also after a failed report, until it is stopped", async () => {
  await startPing();
  expect(reach()).toMatchObject({ latest: "PING", ping: { state: "RUNNING", sent: 0 } });
  await reach().check("TCP");
  expect(offerTcpCheck).not.toHaveBeenCalled();

  vi.mocked(pingReport)
    .mockRejectedValueOnce({ code: "IPC_FAILED", detail: "gone" })
    .mockResolvedValueOnce(running!);
  await vi.advanceTimersByTimeAsync(500);
  expect(reach().error?.code).toBe("IPC_FAILED");
  await vi.advanceTimersByTimeAsync(500);
  expect(reach().ping).toEqual(running);

  vi.mocked(cancelScan).mockResolvedValueOnce(null);
  vi.mocked(pingReport).mockResolvedValueOnce(cancelled!);
  await reach().cancel();
  expect(reach()).toMatchObject({ ping: cancelled, busy: null, error: null });
  await vi.advanceTimersByTimeAsync(3000);
  expect(pingReport).toHaveBeenCalledTimes(3);
});

test("a ping that could not be stopped is still followed", async () => {
  await startPing();
  let fail = (_: unknown) => {};
  vi.mocked(cancelScan).mockReturnValueOnce(new Promise((_, reject) => (fail = reject)));
  const stopped = reach().cancel();
  await vi.advanceTimersByTimeAsync(1500);
  expect(pingReport).not.toHaveBeenCalled();
  fail({ code: "IPC_FAILED", detail: "busy" });
  await stopped;
  expect(reach()).toMatchObject({ busy: null, error: { code: "IPC_FAILED" } });
  vi.mocked(pingReport).mockResolvedValueOnce(running!).mockResolvedValueOnce(cancelled!);
  await vi.advanceTimersByTimeAsync(3000);
  expect(reach().ping).toEqual(cancelled);
  expect(pingReport).toHaveBeenCalledTimes(2);
});

test("a port check is followed to its end", async () => {
  vi.mocked(offerTcpCheck).mockResolvedValueOnce(tcpOffer);
  vi.mocked(startScan).mockResolvedValueOnce(1);
  await reach().check("TCP");
  await reach().approve();
  expect(reach().tcp).toMatchObject({ ports: tcpOffer.ports, results: [] });
  vi.mocked(tcpReport).mockResolvedValueOnce(tcpRunning!).mockResolvedValueOnce(tcpEnded!);
  await vi.advanceTimersByTimeAsync(3000);
  expect(reach().tcp).toEqual(tcpEnded);
  expect(tcpReport).toHaveBeenCalledTimes(2);
});

test("ports are numbers, and the first other word is named", async () => {
  expect(parsePorts(" 80,22 ; 443\t8080, ")).toEqual([80, 22, 443, 8080]);
  expect(parsePorts(" ")).toEqual([]);
  for (const text of ["http", "8a", "-1", "80.5", "1e3", "0x50", "12345678901"]) {
    expect(parsePorts(`80 ${text}`)).toEqual({ text });
  }
  reach().editPorts("80, http");
  await reach().check("TCP");
  expect(reach().error).toEqual({ code: "PORT_NOT_A_NUMBER", text: "http" });
  expect(offerTcpCheck).not.toHaveBeenCalled();
});

test("each way to miss a reply is counted on its own, and breaks the line", () => {
  const { samples } = cancelled!;
  expect(pingCounts(samples)).toEqual({ noReply: 1, notSent: 1 });
  expect(replyRuns(samples).map((run) => run.map(({ rttMs }) => rttMs))).toEqual([[2, 4], [9]]);
  expect(replyRuns([])).toEqual([]);
});

test("every error has a complete sentence, and none asks for a range", () => {
  for (const error of scanErrors) {
    const text = reachErrorText(error);
    expect(text).toMatch(/^[A-Za-z][^{}]*\.$/);
    expect(text).not.toContain("address/prefix");
  }
  const text = reachErrorText({ code: "PORT_NOT_A_NUMBER", text: "http" });
  expect(text).toContain("“http” is not a TCP port");
});
