import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { captureBatch, diagnoses } from "../src/lib/contracts.samples";
import type { CaptureBatch, DiagnosisCase, Observations, ScanReport, Stage } from "../src/lib/contracts";
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { Capture, PORT, SESSION_ID, adapter, commands, open, samples, setNative, start } from "./native";

// The rules run in Rust. Each test brings the UI into one situation of `diagnoses`, checks
// that the UI reports exactly the observations of that situation, and shows the answer
// that the real rules gave for them.

const openDiagnostics = (page: Page) => page.getByRole("button", { name: "Diagnostics" }).click();
const row = (page: Page, stage: Stage) => page.locator(`tr[data-stage="${stage}"]`);
const inspector = (page: Page) => page.getByRole("complementary", { name: "Stage inspector" });
const point = (page: Page) => page.getByLabel("Where does this capture observe?");

const results = (page: Page) =>
  page.locator("tr[data-stage]").evaluateAll((rows) =>
    rows.map((row) => (row as HTMLElement).dataset.result),
  );

async function reported(page: Page): Promise<Observations> {
  const calls = await commands(page, "diagnose");
  return calls.at(-1)!.args.observations as Observations;
}

/** Waits until the UI reports this situation, apart from clock times. */
async function expectReported(page: Page, { observations }: DiagnosisCase) {
  const { probe, application } = observations;
  const expected = {
    ...observations,
    probe: probe && { ...probe, unixMicros: expect.any(Number), ageMs: expect.any(Number) },
    application: application && { ...application, unixMillis: expect.any(Number) },
  };
  await expect.poll(() => reported(page)).toEqual(expected);
}

async function expectShown(page: Page, { diagnosis }: DiagnosisCase) {
  await expect.poll(() => results(page)).toEqual(diagnosis.stages.map(({ status }) => status));
}

/** No stage needs scrolling to be seen. */
async function expectAllStagesInView(page: Page) {
  const hidden = await page.locator(".stages .table-scroll").evaluate((box) => {
    const { bottom } = box.getBoundingClientRect();
    const rows = [...box.querySelectorAll<HTMLElement>("tr[data-stage]")];
    return rows
      .filter((row) => row.getBoundingClientRect().bottom > bottom)
      .map((row) => row.dataset.stage);
  });
  expect(hidden).toEqual([]);
}

/** Pings the device with an answer of the fake native side. */
async function ping(page: Page, finding: object) {
  const report = {
    scanId: 1,
    interface: "en7",
    state: "COMPLETED",
    targetCount: 1,
    results: [
      {
        address: "2.0.0.20",
        arp: { state: "ABSENT" },
        unixMicros: Date.now() * 1000,
        ...finding,
      },
    ],
  } as ScanReport;
  await setNative(page, {
    offer: {
      token: "1",
      interface: "en7",
      addresses: ["2.0.0.20"],
      excluded: [],
      expiresInSeconds: 60,
    },
    report,
  });
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.locator(".adapters tbody tr").first().click();
  await page.getByLabel("Ping one device").fill("2.0.0.20");
  await page.getByRole("button", { name: "Check ping" }).click();
  await page.getByRole("button", { name: "Approve and ping 2.0.0.20" }).click();
  await expect(page.locator(".results tbody tr")).toHaveCount(1);
}

const replied = { status: "REPLIED", rttMs: 0.41 };

async function receive(page: Page) {
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { advanceMs: 10_000, streams: { valid: {} } });
  return capture;
}

test.beforeEach(({ page }) => failOnErrors(page));

test("without observations every stage is unknown", async ({ page }, info) => {
  await open(page);
  await openDiagnostics(page);
  await expectReported(page, diagnoses.nothing);
  expect(await results(page)).toEqual(Array(6).fill("UNKNOWN"));
  await expect(page.getByTestId("focus")).toHaveText("Link");
  await expect(inspector(page)).toContainText("No adapter is chosen");
  await expectNoClippedControls(page);
  await screenshot(page, info, "nothing");
});

test("each stage has its own result, evidence, basis and next step", async ({ page }, info) => {
  await open(page);
  await ping(page, replied);
  await receive(page);
  await setNative(page, { diagnosis: diagnoses.receiving.diagnosis });
  await openDiagnostics(page);
  await expectReported(page, diagnoses.receiving);
  await expectShown(page, diagnoses.receiving);

  await expect(row(page, "LINK")).toContainText("Link up");
  await expect(row(page, "REACHABILITY")).toContainText("2.0.0.20 answered a ping in 0.41 ms");
  await expect(row(page, "UDP")).toContainText("UDP packets: 1. The last one arrived 0.0 s ago");
  await expect(row(page, "D1")).toContainText("Measured");
  await expect(row(page, "RECEIVER_HOST")).toContainText("No evidence");
  await expect(row(page, "APPLICATION")).toContainText("Unknown");

  // Follows the stage where to continue until another one is selected.
  await expect(page.getByTestId("focus")).toHaveText("Receiver host");
  await expect(inspector(page).getByRole("heading", { level: 2 })).toHaveText("Receiver host");
  await expect(inspector(page)).toContainText("Capture on the receiving host");
  await row(page, "D1").getByRole("button").press("Enter");
  await expect(inspector(page).getByRole("heading", { level: 2 })).toHaveText("Free-D D1 validity");
  await expect(inspector(page)).toContainText("Valid bytes do not show that position");
  await expect(inspector(page)).toContainText("Nothing to do for this stage");

  await expectWholeCells(page, ".stages");
  await expectAllStagesInView(page);
  await expectNoClippedControls(page);
  await screenshot(page, info, "receiving");
  // The smallest window, less the 32 px of its title bar.
  await page.setViewportSize({ width: 1120, height: 668 });
  await expectNoClippedControls(page);
});

test("packets at the receiver host do not confirm the application", async ({ page }, info) => {
  await open(page);
  await ping(page, replied);
  await receive(page);
  await setNative(page, { diagnosis: diagnoses.atReceiver.diagnosis });
  await openDiagnostics(page);
  await point(page).selectOption("On the receiving host");
  await expectReported(page, diagnoses.atReceiver);
  await expectShown(page, diagnoses.atReceiver);

  await expect(row(page, "RECEIVER_HOST")).toHaveAttribute("data-result", "CONFIRMED");
  await expect(row(page, "RECEIVER_HOST")).toContainText("Inferred");
  await expect(row(page, "APPLICATION")).toHaveAttribute("data-result", "UNKNOWN");
  await expect(inspector(page).getByRole("heading", { level: 2 })).toHaveText("Application");
  await expect(inspector(page)).toContainText(
    "Packets arrive at the host, but that does not show that the application uses them.",
  );
  for (const name of ["It reacts", "No reaction"]) {
    await expect(page.getByRole("button", { name })).toHaveAttribute("aria-pressed", "false");
  }
  await screenshot(page, info, "receiver-host");
});

test("with a relay, this Mac is not taken for the receiver", async ({ page }, info) => {
  await open(page);
  await ping(page, replied);
  const capture = await receive(page);
  await capture.deliver([], {
    advanceMs: 0,
    streams: { valid: {} },
    relay: {
      ...captureBatch.relay,
      state: "RUNNING",
      path: { ...captureBatch.relay.path, destination: "192.0.2.40:20000" },
      sent: 1,
    } as CaptureBatch["relay"],
  });
  await setNative(page, { diagnosis: diagnoses.relayed.diagnosis });
  await openDiagnostics(page);
  await point(page).selectOption("On the receiving host");
  await expectReported(page, diagnoses.relayed);
  await expectShown(page, diagnoses.relayed);
  await expect(row(page, "RECEIVER_HOST")).toHaveAttribute("data-result", "UNKNOWN");
  await expect(inspector(page).getByRole("heading", { level: 2 })).toHaveText("Receiver host");
  await expect(inspector(page)).toContainText("goes to 192.0.2.40:20000");
  await expect(inspector(page)).toContainText("UDP reports no receipt");
  await expectWholeCells(page, ".stages");
  await expectAllStagesInView(page);
  await screenshot(page, info, "relayed");
});

test("a diagnosis is saved only on request, and the file is named", async ({ page }, info) => {
  await open(page);
  await receive(page);
  await setNative(page, { diagnosis: diagnoses.receiving.diagnosis });
  await openDiagnostics(page);
  await expectShown(page, diagnoses.receiving);
  expect(await commands(page, "save_diagnosis")).toEqual([]);
  await page.getByRole("button", { name: "Save diagnosis" }).click();
  await expect(page.locator(".notice[role=status]")).toContainText(/Saved as diagnosis_.+\.json/);
  const [saved] = await commands(page, "save_diagnosis");
  expect(saved!.args.observations).toMatchObject({ capture: { receivedPackets: 1 } });
  await expectAllStagesInView(page);
  await expectNoClippedControls(page);
  await screenshot(page, info, "saved");

  await setNative(page, { saveError: { code: "STORAGE_FULL" } });
  await page.getByRole("button", { name: "Save diagnosis" }).click();
  await expect(page.getByRole("alert")).toContainText("The diagnosis was not saved");
  await expect(page.getByText("Saved as")).toHaveCount(0);
});

test("only the operator settles the application stage, for one capture", async ({ page }, info) => {
  await open(page);
  await ping(page, replied);
  const capture = await receive(page);
  await openDiagnostics(page);
  await point(page).selectOption("On the receiving host");
  await expectReported(page, diagnoses.atReceiver);

  await setNative(page, { diagnosis: diagnoses.applicationReacts.diagnosis });
  await page.getByRole("button", { name: "It reacts" }).click();
  await expectReported(page, diagnoses.applicationReacts);
  await expect(row(page, "APPLICATION")).toContainText("Operator");
  await expect(page.getByTestId("focus")).toHaveText("Application confirmed");

  await setNative(page, { diagnosis: diagnoses.applicationSilent.diagnosis });
  await page.getByRole("button", { name: "No reaction" }).click();
  await expectReported(page, diagnoses.applicationSilent);
  await expect(row(page, "APPLICATION")).toContainText("No reaction");
  await expect(inspector(page)).toContainText("Compare the camera ID");
  await expectNoClippedControls(page);
  await screenshot(page, info, "application-silent");

  await page.getByRole("button", { name: "Clear answer" }).click();
  await expectReported(page, diagnoses.atReceiver);
  await page.getByRole("button", { name: "It reacts" }).click();
  await expectReported(page, diagnoses.applicationReacts);

  // A new capture is a new situation. The capture point stays, the answer does not.
  await page.getByRole("button", { name: "Stop" }).click();
  await capture.deliver([], { state: { state: "STOPPED" }, last: true });
  await setNative(page, { sessionId: SESSION_ID + 1 });
  await page.getByRole("button", { name: "Start" }).click();
  await expect.poll(async () => (await reported(page)).application).toBeNull();
  expect((await reported(page)).capturePoint).toBe("RECEIVER_HOST");
});

test("silence at a switch port leads to a mirror port or TAP", async ({ page }, info) => {
  await open(page);
  await ping(page, { status: "UNKNOWN", reason: { code: "NO_REPLY" } });
  await page.getByLabel("Capture method").selectOption("Passive capture");
  await start(page, { interface: "en7" });
  await new Capture(page).deliver([], { advanceMs: 12_000 });
  await setNative(page, { diagnosis: diagnoses.silentSwitchPort.diagnosis });
  await openDiagnostics(page);
  await point(page).selectOption("Ordinary switch port");
  await expectReported(page, diagnoses.silentSwitchPort);
  await expectShown(page, diagnoses.silentSwitchPort);

  await expect(row(page, "REACHABILITY")).toContainText("Unknown");
  await expect(row(page, "REACHABILITY")).toContainText("Devices can ignore ping");
  await expect(row(page, "UDP")).toContainText("Not observed");
  await expect(inspector(page).getByRole("listitem").first()).toContainText("mirror (SPAN) port");
  await expect(inspector(page)).toContainText("does not show that the sender is off");
  await expect(page.getByTestId("visibility")).toContainText(
    "promiscuous mode does not change that",
  );
  await expectWholeCells(page, ".stages");
  await expectAllStagesInView(page);
  await screenshot(page, info, "silent-switch-port");
});

test("malformed D1 is named as such and leads to the packet", async ({ page }) => {
  await open(page);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.badHeader, samples.badChecksum], {
    advanceMs: 10_000,
    unattributedChecksumErrors: 1,
  });
  await setNative(page, { diagnosis: diagnoses.malformed.diagnosis });
  await openDiagnostics(page);
  await expectReported(page, diagnoses.malformed);
  await expect(page.getByTestId("focus")).toHaveText("Free-D D1 validity");
  await expect(inspector(page)).toContainText("fail the length or checksum test");
  await expect(inspector(page)).toContainText("Packets with a wrong checksum: 1.");
});

test("an unplugged adapter comes first, and an old ping answer stays visible", async ({ page }, info) => {
  await open(page);
  await ping(page, replied);
  await start(page, { interface: "en7" });
  await new Capture(page).deliver([], { advanceMs: 10_000 });
  await setNative(page, { adapters: [], diagnosis: diagnoses.unplugged.diagnosis });
  await openDiagnostics(page);
  await expectReported(page, diagnoses.unplugged);
  await expectShown(page, diagnoses.unplugged);
  await expect(page.getByTestId("focus")).toHaveText("Link");
  await expect(row(page, "REACHABILITY")).toContainText("before the link was lost");
  await screenshot(page, info, "unplugged");
});

test("a refused passive capture leaves the packet stages unknown", async ({ page }) => {
  await open(page, { code: "PERMISSION_DENIED" });
  await page.getByLabel("Capture method").selectOption("Passive capture");
  await page.getByLabel("Network interface").selectOption("en7");
  await page.getByLabel("UDP port", { exact: true }).fill(String(PORT));
  await page.getByRole("button", { name: "Start" }).click();
  await setNative(page, { diagnosis: diagnoses.noPermission.diagnosis });
  await openDiagnostics(page);
  await expectReported(page, diagnoses.noPermission);
  await expectShown(page, diagnoses.noPermission);
  await expect(row(page, "UDP")).toContainText("nothing could be observed");
});

test("without an answer of the rules no old result is shown", async ({ page }) => {
  await open(page, null, [adapter()]);
  await setNative(page, { diagnosis: diagnoses.receiving.diagnosis });
  await openDiagnostics(page);
  await expect(page.locator("tr[data-stage]")).toHaveCount(6);
  await setNative(page, { diagnosis: null });
  await expect(page.getByRole("alert")).toContainText("The stages could not be evaluated");
  await expect(page.locator("tr[data-stage]")).toHaveCount(0);
  await expect(page.getByTestId("focus")).toHaveText("—");
});

test("opening the diagnosis starts nothing and sends nothing", async ({ page }) => {
  await open(page);
  await openDiagnostics(page);
  await expect.poll(async () => (await commands(page, "diagnose")).length).toBeGreaterThan(1);
  const all = await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));
  expect([...new Set(all)].sort()).toEqual(["app_info", "diagnose", "list_nics", "update_settings"]);
  await page.getByRole("button", { name: "Free-D capture" }).click();
  const before = (await commands(page, "diagnose")).length;
  await page.waitForTimeout(1500);
  expect((await commands(page, "diagnose")).length).toBe(before);
});
