import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { adapterId, addressRuns, byAddress, ipv4Methods, maskOf, speedText } from "./adapters";
import { cancelScan, offerScan, scanReport, startScan } from "./api";
import { initialCapture, useCapture } from "./capture";
import { nicInventory, scanErrors, scanOffer, scanReports } from "./contracts.samples";
import type { NicInventory, ScanOffer, ScanReport } from "./contracts";
import { scanErrorText } from "./errors";
import { initialNetwork, useNetwork } from "./network";

vi.mock("./api", () => ({
  cancelScan: vi.fn(),
  offerScan: vi.fn(),
  scanReport: vi.fn(),
  startScan: vi.fn(),
}));

const nics: NicInventory = nicInventory;
const id = adapterId(nics.adapters[0]!);
const [running, completed, cancelled] = scanReports as ScanReport[];
const network = () => useNetwork.getState();

beforeEach(() => {
  vi.resetAllMocks();
  vi.useFakeTimers();
  useCapture.setState({ ...initialCapture, nics });
  useNetwork.setState({ ...initialNetwork, selected: id, range: " 2.0.0.0/30 " });
});
afterEach(() => vi.useRealTimers());

async function startRunning() {
  vi.mocked(offerScan).mockResolvedValueOnce(scanOffer);
  vi.mocked(startScan).mockResolvedValueOnce(running!.scanId);
  await network().check("SCAN");
  await network().approve();
}

test("a check asks for the typed range and starts nothing", async () => {
  vi.mocked(offerScan).mockResolvedValueOnce(scanOffer);
  await network().check("SCAN");
  expect(offerScan).toHaveBeenCalledExactlyOnceWith({ interface: "en7", range: "2.0.0.0/30" });
  expect(network().pending?.offer).toEqual(scanOffer);
  await vi.advanceTimersByTimeAsync(120_000);
  expect(startScan).not.toHaveBeenCalled();
});

test("without a pending offer an approval starts nothing", async () => {
  await network().approve();
  expect(startScan).not.toHaveBeenCalled();
});

test("an offer that arrives after a change is not shown for approval", async () => {
  for (const change of [
    () => network().edit({ range: "2.0.0.0/31" }),
    () => network().select("another"),
    () => network().discard(),
  ]) {
    useNetwork.setState({ selected: id });
    let answer = (_: ScanOffer) => {};
    vi.mocked(offerScan).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const checked = network().check("SCAN");
    change();
    answer(scanOffer);
    await checked;
    expect(network()).toMatchObject({ pending: null, busy: null });
  }
});

test("one approval starts one scan, with the token of the offer", async () => {
  vi.mocked(offerScan).mockResolvedValueOnce(scanOffer);
  vi.mocked(startScan).mockResolvedValue(1);
  await network().check("SCAN");
  await Promise.all([network().approve(), network().approve()]);
  expect(startScan).toHaveBeenCalledExactlyOnceWith(scanOffer.token);
});

test("a running scan is followed to its end, also after a failed report", async () => {
  await startRunning();
  expect(network().report).toMatchObject({ state: "RUNNING", targetCount: 2, results: [] });
  await network().check("SCAN");
  expect(offerScan).toHaveBeenCalledTimes(1);

  vi.mocked(scanReport)
    .mockRejectedValueOnce({ code: "IPC_FAILED", detail: "gone" })
    .mockResolvedValueOnce(running!)
    .mockResolvedValueOnce(completed!);
  await vi.advanceTimersByTimeAsync(250);
  expect(network().error?.code).toBe("IPC_FAILED");
  await vi.advanceTimersByTimeAsync(500);
  expect(network().report).toEqual(completed);
  await vi.advanceTimersByTimeAsync(2000);
  expect(scanReport).toHaveBeenCalledTimes(3);
});

test("a late report does not replace the result of a cancel", async () => {
  await startRunning();
  let answer = (_: ScanReport) => {};
  vi.mocked(scanReport).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  await vi.advanceTimersByTimeAsync(250);
  vi.mocked(cancelScan).mockResolvedValueOnce(cancelled!);
  await network().cancel();
  answer(running!);
  await vi.advanceTimersByTimeAsync(1000);
  expect(network()).toMatchObject({ report: cancelled, busy: null });
  expect(scanReport).toHaveBeenCalledTimes(1);
});

test("an absent adapter is refused without asking Rust", async () => {
  useCapture.setState({ nics: { adapters: [{ ...nics.adapters[0]!, present: false }] } });
  await network().check("SCAN");
  expect(network().error).toEqual({ code: "ADAPTER_NOT_FOUND" });
  expect(offerScan).not.toHaveBeenCalled();
});

test("addresses are sorted and joined by value", () => {
  expect(["2.0.0.10", "2.0.0.9", "10.0.0.1", "2.0.1.0"].sort(byAddress)).toEqual([
    "2.0.0.9",
    "2.0.0.10",
    "2.0.1.0",
    "10.0.0.1",
  ]);
  expect(addressRuns(["2.0.0.254", "2.0.0.255", "2.0.1.0", "2.0.1.2"])).toEqual([
    "2.0.0.254–2.0.1.0",
    "2.0.1.2",
  ]);
  expect(addressRuns([])).toEqual([]);
});

test("masks, speeds and methods are written as macOS users know them", () => {
  expect([1, 8, 20, 24, 31, 32].map(maskOf)).toEqual([
    "128.0.0.0",
    "255.0.0.0",
    "255.255.240.0",
    "255.255.255.0",
    "255.255.255.254",
    "255.255.255.255",
  ]);
  expect([null, 1e8, 1e9, 2.5e9].map(speedText)).toEqual(["—", "100 Mbps", "1 Gbps", "2.5 Gbps"]);
  // The other services of this sample are not enabled.
  expect(ipv4Methods(nics.adapters[0]!)).toEqual(["STATIC"]);
});

test("every scan error has a complete sentence", () => {
  for (const error of scanErrors) {
    expect(scanErrorText(error)).toMatch(/^[A-Za-z][^{}]*\.$/);
  }
});
