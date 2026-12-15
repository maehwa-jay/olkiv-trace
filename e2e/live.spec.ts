import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { relayStates } from "../src/lib/contracts.samples";
import type { D1Frame, RelayStatus } from "../src/lib/contracts";
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, commands, open, samples, start } from "./native";

// The native side is a fake. `samples.valid` is the vector of the addendum, decoded by Rust.

const { valid, camera1, badChecksum, badHeader } = samples;
const [running] = relayStates as RelayStatus[];
const NOTHING = Array(6).fill("—");
const CAMERA_7 = ["1234.500", "-567.750", "1500.125", "90.000", "-45.500", "2.250"];

const live = (page: Page) => page.getByTestId("live-pose");
const axes = (page: Page) => live(page).locator(".pose strong");
const state = (page: Page) => page.getByTestId("live-state");
const note = (page: Page) => page.getByTestId("live-note");
const received = (page: Page) => page.getByTestId("reception").locator("dd");

/** Every row of the aside is inside the window, without scrolling. */
async function expectInspectorFits(page: Page) {
  const room = await page
    .locator(".inspector")
    .evaluate((aside) => [aside.scrollHeight - aside.clientHeight, aside.scrollWidth - aside.clientWidth]);
  expect(room).toEqual([0, 0]);
}

// The clock of the page stands still, so that a slow machine cannot make a position too old.
test.beforeEach(async ({ page }) => {
  failOnErrors(page);
  await page.clock.install({ time: new Date(2026, 0, 2, 3, 0) });
  await page.clock.pauseAt(new Date(2026, 0, 2, 3, 4));
});

test("receive only: waiting, live, no valid D1 and stopped look different", async ({ page }, info) => {
  await open(page);
  await expect(state(page)).toHaveText("NOT RECEIVING");
  await expect(axes(page)).toHaveText(NOTHING);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([]);
  await expect(state(page)).toHaveText("WAITING FOR UDP");
  await expect(received(page)).toHaveText(["0", "0", "0", "0", "0", "—", "—"]);
  await screenshot(page, info, "waiting");

  await capture.deliver([valid, badChecksum, badHeader, valid], {
    streams: { valid: { checksumErrors: 1 } },
  });
  await expect(state(page)).toHaveText("VALID D1");
  await expect(axes(page)).toHaveText(CAMERA_7);
  await expect(live(page)).toContainText("CAM 07");
  await expect(received(page)).toHaveText([
    "4",
    "2",
    "1",
    "1",
    "0",
    "59.94 Hz",
    /^\d\d:04:05\.200$/,
  ]);
  await expect(page.getByTestId("relay-state")).toContainText("Receive only");
  await expectNoClippedControls(page);
  await expectInspectorFits(page);
  await screenshot(page, info, "receive-only");

  // Damaged packets go on, and the position has become too old.
  const silent = { pose: null, lastSeenAgeMs: 1500, checksumErrors: 2 };
  await capture.deliver([badChecksum], {
    streams: { valid: silent },
    reception: { signal: "NO_VALID_D1" },
  });
  await expect(state(page)).toHaveText("NO VALID D1");
  await expect(axes(page)).toHaveText(NOTHING);
  await expect(live(page).locator(".lens-row")).toHaveText(["Zoom—", "Focus—"]);
  await screenshot(page, info, "no-valid-d1");

  await capture.deliver([], {
    streams: { valid: { ...silent, lastSeenAgeMs: 4000 } },
    reception: { signal: "UDP_STOPPED", lastPacketAgeMs: 2500 },
  });
  await expect(state(page)).toHaveText("UDP STOPPED");
  await expect(axes(page)).toHaveText(NOTHING);
  await expect(note(page)).toContainText("1.5 s after the last valid D1");
  await expect(received(page).first()).toHaveText("5");
  await screenshot(page, info, "udp-stopped");

  // It comes back without any action.
  await capture.deliver([valid], { streams: { valid: {} } });
  await expect(axes(page)).toHaveText(CAMERA_7);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(state(page)).toHaveText("NOT RECEIVING");
  await expect(axes(page)).toHaveText(NOTHING);
});

test("a position goes by itself when the native side falls silent", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([valid], { streams: { valid: {} } });
  await expect(axes(page)).toHaveText(CAMERA_7);
  await page.clock.runFor(1400);
  await expect(axes(page)).toHaveText(CAMERA_7);
  await page.clock.runFor(100);
  await expect(state(page)).toHaveText("NO UPDATES");
  await expect(axes(page)).toHaveText(NOTHING);
});

test("the extreme values are shown whole", async ({ page }, info) => {
  await open(page);
  await start(page);
  const low = 2 ** 23;
  const pose: D1Frame = {
    ...valid.d1!,
    xMm: -low / 64,
    yMm: (low - 1) / 64,
    zMm: -low / 64,
    panDeg: -low / 32768,
    tiltDeg: (low - 1) / 32768,
    rollDeg: -1 / 32768,
    zoomRaw: 2 ** 24 - 1,
    focusRaw: 2 ** 24 - 1,
  };
  await new Capture(page).deliver([valid], { streams: { valid: { pose } } });
  await expect(axes(page)).toHaveText([
    "-131072.000",
    "131071.984",
    "-131072.000",
    "-256.000",
    "256.000",
    "-0.000",
  ]);
  const cells = axes(page);
  const cut = await cells.evaluateAll((all) => all.filter((e) => e.scrollWidth > e.clientWidth).length);
  expect(cut).toBe(0);
  await screenshot(page, info, "boundary");
});

test("each camera shows its own position, and a silent one shows none", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid, camera1], { streams: { valid: {}, camera1: { pps: 29.97 } } });
  await expect(axes(page)).toHaveText(Array(6).fill("0.000"));
  await expect(page.getByTestId("reception")).toContainText("CAM 01");
  await page.getByRole("button", { name: "CAM 07" }).click();
  await expect(axes(page)).toHaveText(CAMERA_7);
  await capture.deliver([camera1], {
    streams: { camera1: {}, valid: { pose: null, lastSeenAgeMs: 1600, activity: "QUIET" } },
  });
  await expect(axes(page)).toHaveText(NOTHING);
  await expect(note(page)).toContainText("Other cameras are live");
  await screenshot(page, info, "camera-silent");
});

test("the live position stays apart from the selected packet and the paused display", async ({ page }) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  const streams = { valid: {} };
  await capture.deliver([valid], { streams });
  await page.locator('tr[data-seq="1"]').click();
  await expect(live(page)).toHaveCount(0);
  await expect(page.getByTestId("transform")).toBeVisible();
  await page.getByRole("button", { name: "Pause display" }).click();
  await page.getByRole("tab", { name: "Live position" }).click();
  const pose = { ...valid.d1!, xMm: -2 };
  await capture.deliver([valid], { streams: { valid: { pose } } });
  await expect(axes(page).first()).toHaveText("-2.000");
  await expect(note(page)).toContainText("stays live while the display is paused");
  await page.getByRole("tab", { name: "Selected packet" }).click();
  await expect(page.getByTestId("transform").locator(".pose strong").first()).toHaveText("1234.500");
});

test("with a relay, received and sent are counted apart and no receipt is claimed", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  const relay = { ...running!, sent: 2, filtered: 1, sendErrors: 3, lastSendError: 65, queueDrops: 4 };
  await capture.deliver([valid, valid, badHeader], { streams: { valid: {} }, relay });
  await expect(axes(page)).toHaveText(CAMERA_7);
  await expect(page.getByTestId("relay-state")).toHaveText("On, to 2.0.0.5:20000");
  const sent = page.getByTestId("relay-counters");
  await expect(sent.locator("dt")).toHaveText([
    "Sent by this Mac",
    "Send errors",
    "Other senders, not relayed",
    "Relay queue drops",
  ]);
  await expect(sent.locator("dd")).toHaveText(["2", "3 · last OS error 65", "1", "4"]);
  await expect(received(page).first()).toHaveText("3");
  const aside = page.locator(".inspector");
  await expect(aside).toContainText("does not show that the destination received it");
  await expectNoClippedControls(page);
  await screenshot(page, info, "relay");

  const nothing = { ...running!, sent: 0, filtered: 3 };
  await capture.deliver([valid], { streams: { valid: {} }, relay: nothing });
  await expect(page.getByTestId("relay-finding")).toContainText("allowed sender 192.168.1.3");

  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "UDP relay" }).click();
  await capture.deliver([valid], { streams: { valid: {} }, relay });
  await expect(state(page)).toHaveText("VALID D1");
  await expect(received(page).first()).toHaveText("5");
  await expect(page.getByRole("button", { name: "Stop relay" })).toBeInViewport({ ratio: 1 });
  await expectNoClippedControls(page);
  await screenshot(page, info, "relay-panel");
});

test("a profile keeps the relay addresses, and loading it starts nothing", async ({ page }, info) => {
  await open(page);
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "Profiles" }).click();
  const editor = page.getByRole("form", { name: "Profile editor" });
  await editor.getByLabel("Name", { exact: true }).fill("Stage");
  await editor.getByLabel("UDP ports").fill("20000");
  for (const [label, value] of [
    ["Relay receives on", "192.168.1.77"],
    ["Relay allowed sender", "192.168.1.3"],
    ["Relay sends from", "2.0.0.53"],
    ["Relay destination", "2.0.0.5"],
    ["Relay destination port", "20000"],
  ] as const) {
    await editor.getByLabel(label, { exact: true }).fill(value);
  }
  await editor.getByRole("button", { name: "Save" }).click();
  const [created] = await commands(page, "create_profile");
  expect((created!.args.input as { relay: unknown }).relay).toEqual({
    listen: "192.168.1.77",
    sender: "192.168.1.3",
    source: "2.0.0.53",
    destination: "2.0.0.5",
    destinationPort: 20000,
  });
  await editor.getByRole("button", { name: "Load" }).click();
  await expect(page.getByTestId("loaded")).toContainText("The relay is off");
  await expect(page.getByLabel("Listen address")).toHaveValue("192.168.1.77");
  await expectNoClippedControls(page);
  await screenshot(page, info, "profile");

  await page.getByRole("tab", { name: "UDP relay" }).click();
  const panel = page.getByRole("tabpanel", { name: "UDP relay" });
  await expect(panel.getByLabel("Destination device")).toHaveValue("2.0.0.5");
  await expect(page.getByTestId("relay-example")).toHaveCount(0);
  for (const name of ["start_capture", "plan_relay", "start_relay"]) {
    expect(await commands(page, name)).toEqual([]);
  }
});
