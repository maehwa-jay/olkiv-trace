import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import type { FolderEntry, RecordingStatus } from "../src/lib/contracts";
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { Capture, SESSION_ID, commands, open, samples, setNative, start } from "./native";

const FILE = "Stage_2026-01-02_03-04-05.jsonl";

const status = (change: Partial<RecordingStatus> = {}) =>
  ({
    state: "RECORDING",
    file: FILE,
    kind: "PAYLOADS",
    records: 1234,
    bytes: 3_200_000,
    maxBytes: 1_000_000_000,
    missed: 0,
    ...change,
  }) as RecordingStatus;

const entry = (change: Partial<FolderEntry> = {}): FolderEntry => ({
  file: FILE,
  kind: "PAYLOADS",
  bytes: 3_200_000,
  modifiedUnixMillis: Date.UTC(2026, 0, 2, 3, 4, 5),
  active: false,
  diagnosis: false,
  ...change,
});

const record = (page: Page) => page.getByRole("button", { name: /^Record/ });
const toolbarExport = (page: Page) => page.locator(".toolbar").getByRole("button", { name: "Export" });
const notice = (page: Page) => page.getByTestId("recording");
const file = (page: Page) => page.getByRole("complementary", { name: "File" });
const row = (page: Page, name: string) => page.locator(`tr[data-file="${name}"]`);
const openSessions = (page: Page) => page.getByRole("button", { name: "Sessions" }).click();

test.beforeEach(({ page }) => failOnErrors(page));

test("nothing is recorded until Record is pressed, and then it shows", async ({ page }, info) => {
  await open(page);
  await expect(record(page)).toBeDisabled();
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await expect(record(page)).toHaveAttribute("aria-pressed", "false");
  await expect(toolbarExport(page)).toBeDisabled();
  expect(await commands(page, "start_recording")).toEqual([]);
  await expect(page.locator(".footer")).not.toContainText("REC");

  await setNative(page, { recording: status({ records: 0, bytes: 120 }) });
  await record(page).click();
  await expect(record(page)).toHaveAttribute("aria-pressed", "true");
  const [call] = await commands(page, "start_recording");
  expect(call!.args).toEqual({
    sessionId: SESSION_ID,
    name: expect.stringMatching(/^capture_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d$/),
    maxBytes: 1_000_000_000,
  });

  await capture.deliver([samples.valid], { streams: { valid: {} }, recording: status() });
  await expect(page.locator(".footer")).toContainText("REC 1,234 · 3.2 MB");
  await expect(notice(page)).toHaveCount(0);
  await expect(toolbarExport(page)).toBeDisabled();

  // The display pause stops neither the recording nor its counter.
  await page.getByRole("button", { name: "Pause display" }).click();
  await capture.deliver([samples.valid], {
    streams: { valid: {} },
    recording: status({ records: 2000, missed: 17 }),
  });
  await expect(page.locator(".footer")).toContainText("REC 2,000");
  await expect(page.locator(".footer")).toContainText("NOT SAVED 17");
  await expect(notice(page)).toContainText("17 packets or frames are missing in the recording");
  await expectNoClippedControls(page);
  await screenshot(page, info, "recording");
  // The smallest window, less the 32 px of its title bar.
  await page.setViewportSize({ width: 1120, height: 668 });
  await expectNoClippedControls(page);

  await setNative(page, { recording: status({ state: "STOPPED" }) });
  await record(page).click();
  await expect(record(page)).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByRole("button", { name: "Stop" })).toBeVisible();
  await expect(toolbarExport(page)).toBeEnabled();
});

test("a recording that ended on its own says why, while the capture goes on", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  const deliver = (recording: RecordingStatus) =>
    capture.deliver([samples.valid], { streams: { valid: {} }, recording });
  await deliver(status({ state: "SIZE_LIMIT_REACHED", missed: 1 }));
  await expect(notice(page)).toContainText("reached its limit of 1 GB");
  await expect(page.getByRole("status")).toHaveText("CAPTURING");
  await expect(page.locator(".footer")).not.toContainText("REC");
  await expect(record(page)).toBeEnabled();

  await deliver(status({ state: "FAILED", error: { code: "STORAGE_FULL" }, missed: 40 }));
  await expect(notice(page)).toContainText("The disk is full.");
  await expect(page.getByRole("status")).toHaveText("CAPTURING");
  await screenshot(page, info, "disk-full");

  // A new attempt is refused as well.
  await setNative(page, { recording: { code: "STORAGE_FULL" } });
  await record(page).click();
  await expect(page.getByRole("alert")).toHaveText("The disk is full.");
  await expect(record(page)).toHaveAttribute("aria-pressed", "false");
});

test("name and limit apply to the next recording, and a bad name is explained", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([samples.valid], { streams: { valid: {} } });
  await openSessions(page);
  await page.getByLabel("Name").fill("../Stage");
  await page.getByLabel("Size limit").selectOption({ label: "100 MB" });
  await setNative(page, { recording: { code: "INVALID_NAME" } });
  await record(page).click();
  await expect(page.getByRole("alert")).toContainText("without slashes");
  const [call] = await commands(page, "start_recording");
  expect(call!.args.name).toMatch(/^\.\.\/Stage_/);
  expect(call!.args.maxBytes).toBe(100_000_000);
  await page.getByLabel("Name").fill("Stage");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a finished recording is exported, and what is missing is named", async ({ page }, info) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([samples.valid], {
    streams: { valid: {} },
    recording: status({ state: "STOPPED" }),
  });
  const files = [
    entry(),
    entry({ file: "Stage_frames.pcap", kind: "PCAP", bytes: 987_654_321 }),
    entry({ file: "running.jsonl", active: true }),
    entry({ file: "old.csv", kind: "CSV", bytes: 900 }),
  ];
  await setNative(page, {
    recordings: { folder: "/Users/test/Library/Application Support/TRACE/recordings", files },
    exported: {
      file: "Stage_2026-01-02_03-04-05.csv",
      packets: 1234,
      skippedFrames: null,
      incomplete: false,
    },
  });
  await toolbarExport(page).click();
  await expect(page.getByRole("heading", { name: "Sessions" })).toBeVisible();
  await expect(row(page, FILE)).toHaveClass("selected");
  await expect(file(page)).toContainText("this is not a pcap file");
  expect(await commands(page, "export_recording")).toEqual([]);

  await file(page).getByRole("button", { name: "Export CSV" }).click();
  await expect(page.getByTestId("exported")).toHaveText(/\.csv has 1,234 packets\.\s*$/);
  const [call] = await commands(page, "export_recording");
  expect(call!.args).toEqual({ file: FILE, format: "CSV" });
  await expectNoClippedControls(page);
  await expectWholeCells(page, ".recordings");
  await screenshot(page, info, "sessions");

  await row(page, "Stage_frames.pcap").click();
  await expect(page.getByTestId("exported")).toHaveCount(0);
  const skippedFrames = { fragmented: 2, truncated: 0, malformed: 1, ipv6: 0, otherProtocol: 4 };
  await setNative(page, {
    exported: { file: "x.json", packets: 1, skippedFrames, incomplete: true },
  });
  await file(page).getByRole("button", { name: "Export JSON" }).click();
  await expect(page.getByTestId("exported")).toContainText("7 frames without usable UDP");
  await expect(page.getByTestId("exported")).toContainText("damaged or cut off");

  await row(page, "running.jsonl").click();
  await expect(file(page).getByRole("button", { name: "Export CSV" })).toBeDisabled();
  await row(page, "old.csv").click();
  await expect(file(page).getByRole("button", { name: /Export/ })).toHaveCount(0);
  await file(page).getByRole("button", { name: "Show in Finder" }).click();
  expect((await commands(page, "reveal_recording"))[0]!.args).toEqual({ file: "old.csv" });
});

test("an empty folder and a failed export are explained", async ({ page }) => {
  await open(page);
  await openSessions(page);
  await expect(page.getByText("No recordings yet")).toBeVisible();
  await expect(file(page)).toContainText("Select a file");
  await setNative(page, { recordings: { folder: "/recordings", files: [entry()] } });
  await page.getByRole("button", { name: "Refresh" }).click();
  await row(page, FILE).getByRole("button").press("Enter");
  await setNative(page, { exported: { code: "STORAGE_FULL" } });
  await file(page).getByRole("button", { name: "Export JSON" }).click();
  await expect(page.getByRole("alert")).toHaveText("The disk is full.");
  await expect(page.getByTestId("exported")).toHaveCount(0);
});
