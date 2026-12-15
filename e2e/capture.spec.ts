import { expect, test } from "@playwright/test";
import type { Page, TestInfo } from "@playwright/test";
import { Capture, SESSION_ID, adapter, commands, open, samples, start } from "./native";

const { valid, camera1, badChecksum, badHeader, tooShort, cutOff } = samples;

const inspector = (page: Page) => page.getByRole("complementary", { name: "Packet inspector" });
const row = (page: Page, seq: number) => page.locator(`tr[data-seq="${seq}"]`);
const scroller = (page: Page) => page.locator(".table-scroll");
const stat = (page: Page, name: string | RegExp) => page.getByRole("group", { name });
// Not exactly 1, because the list has a fractional height and may cut off part of a pixel.
const WHOLE_ROW = { ratio: 0.98 };
const status = (page: Page) => page.getByRole("status");

/** Saved only on request, so that a test run does not change the evidence. */
async function screenshot(page: Page, info: TestInfo, name: string) {
  const dir = process.env.TRACE_SCREENSHOTS;
  if (dir) await page.screenshot({ path: `${dir}/${name}-${info.project.name}.png` });
}

/** Every primary control is fully inside the window and shows its whole label. */
async function expectNoClippedControls(page: Page) {
  const clipped = await page.evaluate(() => {
    const controls = document.querySelectorAll<HTMLElement>(
      ".toolbar :is(button, input, select, .live), .nav button, .panelhead :is(button, input), .packets th, .stat",
    );
    const problems: string[] = [];
    const text = document.createElement("canvas").getContext("2d")!;
    for (const element of controls) {
      const name = element.getAttribute("aria-label") ?? element.textContent ?? "";
      const box = element.getBoundingClientRect();
      const inside =
        box.width > 0 &&
        box.left >= 0 &&
        box.top >= 0 &&
        box.right <= innerWidth &&
        box.bottom <= innerHeight;
      const heading = element.tagName === "TH";
      // A narrow packet table scrolls sideways, so its headings may be out of sight.
      if (!inside && !heading) problems.push(`${name} is outside the window`);
      if (element.scrollWidth > element.clientWidth + 1) problems.push(`${name} is cut off`);
      const style = getComputedStyle(element);
      if (element instanceof HTMLSelectElement) {
        text.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
        const room =
          element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
        const label = element.selectedOptions[0]!.label;
        if (text.measureText(label).width > room) problems.push(`${label} is cut off`);
      }
      const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
      if (heading ? box.height < 29 : !element.contains(hit)) {
        problems.push(`${name} is covered or too low`);
      }
    }
    const { scrollWidth, scrollHeight } = document.documentElement;
    if (scrollWidth > innerWidth || scrollHeight > innerHeight) problems.push("the page overflows");
    return { count: controls.length, problems };
  });
  expect(clipped.count).toBeGreaterThan(20);
  expect(clipped.problems).toEqual([]);
}

test.beforeEach(({ page }) => {
  // Includes violations of the content security policy.
  page.on("console", (message) => {
    if (message.type() === "error") throw new Error(message.text());
  });
  page.on("pageerror", (error) => {
    throw error;
  });
});

test("without a capture no number is shown", async ({ page }, info) => {
  await open(page);
  await expect(status(page)).toHaveText("NOT CAPTURING");
  const values = page.locator(".statvalue, .heading-meta strong");
  await expect(values).toHaveText(["—", "—", "—", "—", "—"]);
  for (const part of [".stats", ".chart", ".table-scroll", ".heading-meta", ".inspector"]) {
    expect(await page.locator(part).innerText()).not.toMatch(/\d/);
  }
  const counters = await page.locator(".footer .group").first().innerText();
  expect(counters).not.toMatch(/\d/);
  await expect(page.getByText("No packets. Choose an interface")).toBeVisible();
  await expect(page.locator(".chart svg")).toHaveCount(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "empty");
});

test("a live capture shows what was delivered, with no clipped control", async ({ page }, info) => {
  await open(page);
  const request = await start(page, { interface: "en7" });
  expect(request).toEqual({
    source: { provider: "DIRECT_UDP", address: "0.0.0.0", port: 45127, interface: "en7" },
    expectedRate: 59.94,
  });
  await expect(status(page)).toHaveText("WAITING");
  await expect(page.locator('[data-status="WAITING"]')).toBeVisible();

  const capture = new Capture(page);
  for (let index = 0; index < 120; index += 1) {
    await capture.deliver([valid, camera1, valid], {
      advanceMs: 500,
      streams: {
        valid: {
          pps: index < 4 ? null : index === 70 ? 48.5 : 59.94 + Math.sin(index) * 0.3,
          validPackets: (index + 1) * 2,
          checksumErrors: 1,
        },
        camera1: { pps: index < 4 ? null : 29.97, validPackets: index + 1, movement: "MOVING" },
      },
    });
  }
  await capture.deliver([badChecksum, badHeader, valid, camera1], {
    streams: {
      valid: { validPackets: 241, checksumErrors: 2 },
      camera1: { pps: 29.97, validPackets: 121, movement: "MOVING" },
    },
  });

  await expect(status(page)).toHaveText("CAPTURING");
  await expect(stat(page, "Active streams")).toContainText("02/ 02");
  await expect(stat(page, "Packet rate · CAM 01")).toContainText("29.97pps");
  await expect(stat(page, "Checksum errors")).toContainText("02Valid D1 packets: 362");
  await expect(page.locator(".heading-meta strong")).toHaveText("00:01:00");

  await page.getByRole("button", { name: "CAM 07" }).click();
  await expect(stat(page, "Packet rate · CAM 07")).toContainText("59.94pps");
  await expect(stat(page, "Inter-arrival jitter")).toContainText("0.26ms");
  await expect(page.locator(".chart polyline")).toHaveCount(2);

  await row(page, 363).click();
  const details = inspector(page);
  await expect(details).toContainText("VALID D1");
  await expect(details).toContainText("2.0.0.20");
  await expect(details.locator(".kv .ok")).toHaveText("PASS");
  await expect(details.locator(".pose strong")).toHaveText([
    "1234.500",
    "-567.750",
    "1500.125",
    "90.000",
    "-45.500",
    "2.250",
  ]);
  const payload = await details.getByTestId("payload").innerText();
  expect(payload.replace(/\s/g, "")).toBe(valid.payloadHex);

  await expectNoClippedControls(page);
  await screenshot(page, info, "capture");
});

test("the inspector keeps the selected packet while new ones arrive", async ({ page }) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  const streams = { valid: {}, camera1: {} };
  await capture.deliver([valid, camera1], { streams });
  await row(page, 1).click();
  const before = await inspector(page).innerText();
  expect(before).toContain("# 1 ·");

  for (let index = 0; index < 5; index += 1) {
    await capture.deliver(Array(60).fill(camera1), { streams });
  }
  await expect(row(page, 302)).toBeVisible();
  expect(await inspector(page).innerText()).toBe(before);

  // Also after the packet has left the history.
  for (let index = 0; index < 20; index += 1) {
    await capture.deliver(Array(500).fill(camera1), { streams });
  }
  await expect(page.locator(".footer")).toContainText("HISTORY REMOVED 302");
  await expect(page.locator(".tablefoot")).toContainText("Showing 10,000 of 10,000 packets");
  expect(await inspector(page).innerText()).toBe(before);
});

test("packets that are not valid D1 show no transform and no checksum pass", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([badChecksum, badHeader, tooShort, cutOff], {
    unattributedChecksumErrors: 1,
  });
  await expect(status(page)).toHaveText("NO VALID D1");
  await expect(stat(page, "Active streams")).toContainText("00/ 00");
  await expect(stat(page, "Checksum errors")).toContainText("01");

  const cases = [
    { seq: 1, tag: "D1 invalid", pill: "INVALID D1", checksum: "FAIL", finding: "add up to 1B" },
    { seq: 2, tag: "UDP", pill: "OTHER UDP", checksum: "N/A", finding: "Not a Free-D D1" },
    { seq: 3, tag: "UDP", pill: "OTHER UDP", checksum: "N/A", finding: "Not a Free-D D1" },
    { seq: 4, tag: "D1 invalid", pill: "INVALID D1", checksum: "N/A", finding: "has 4 bytes" },
  ];
  const details = inspector(page);
  for (const { seq, tag, pill, checksum, finding } of cases) {
    await expect(row(page, seq).locator(".cell-tag")).toHaveText(tag);
    await expect(row(page, seq).locator("td").last()).toHaveText("—");
    await row(page, seq).click();
    await expect(details.locator(".pill")).toHaveText(pill);
    await expect(details.locator(".kv dd").last()).toHaveText(checksum);
    await expect(details).toContainText(finding);
    await expect(details).not.toContainText("PASS");
    await expect(details.getByTestId("transform")).toHaveCount(0);
    await expect(details.locator(".pose")).toHaveCount(0);
  }
  await expect(row(page, 2)).toContainText("unknown");
});

test("a display pause holds the view while the capture goes on", async ({ page }) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid, valid], { streams: { valid: { pps: 50 } } });
  await page.getByRole("button", { name: "Pause display" }).click();
  await capture.deliver([valid, valid, valid], { streams: { valid: { pps: 60 } } });

  await expect(page.locator('[data-status="PAUSED"]')).toContainText("3 packets received since");
  await expect(page.locator(".tablefoot")).toContainText("Showing 2 of 2 packets");
  await expect(stat(page, /Packet rate/)).toContainText("50.00");
  await expect(status(page)).toHaveText("CAPTURING");
  await expect(page.locator(".footer")).toContainText("RX 5");
  expect(await commands(page, "stop_capture")).toEqual([]);

  await page.getByRole("button", { name: "Resume display" }).click();
  await expect(page.locator('[data-status="PAUSED"]')).toHaveCount(0);
  await expect(page.locator(".tablefoot")).toContainText("Showing 5 of 5 packets");
  await expect(stat(page, /Packet rate/)).toContainText("60.00");

  await page.getByRole("button", { name: "Stop" }).click();
  await expect(status(page)).toHaveText("STOPPED");
  expect((await commands(page, "stop_capture")).map(({ args }) => args)).toEqual([
    { sessionId: SESSION_ID },
  ]);
  await expect(page.getByRole("button", { name: "Start" })).toBeEnabled();
});

test("packets are filtered by address, port, type and camera", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([valid, camera1, badChecksum, badHeader], {
    streams: { valid: {}, camera1: {} },
  });
  const shown = () =>
    page.locator("tr[data-seq]").evaluateAll((rows) => rows.map((row) => row.dataset.seq));
  const filter = page.getByLabel("Filter packets");
  for (const [text, expected] of [
    ["2.0.0.21", ["2"]],
    [":50000", ["4", "3", "1"]],
    ["50001", ["2"]],
    ["7", ["1"]],
    ["invalid", ["3"]],
    ["free-d 45127", ["2", "1"]],
    ["2.0.0.99", []],
  ] as const) {
    await filter.fill(text);
    expect(await shown(), text).toEqual(expected);
  }
  await expect(page.getByText("No packets match this filter.")).toBeVisible();
  await page.getByRole("button", { name: "Clear filter" }).click();
  await page.getByRole("tab", { name: "Free-D" }).click();
  expect(await shown()).toEqual(["3", "2", "1"]);
  await page.getByRole("tab", { name: "Other UDP" }).click();
  expect(await shown()).toEqual(["4"]);
});

test("the packet table draws only visible rows and keeps the reading position", async ({ page }) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  const streams = { valid: {} };
  for (let index = 0; index < 8; index += 1) {
    await capture.deliver(Array(500).fill(valid), { streams });
  }
  await expect(row(page, 4000)).toBeVisible();
  expect(await page.locator("tr[data-seq]").count()).toBeLessThan(60);

  await scroller(page).evaluate((element) => (element.scrollTop = 30 * 1000 + 10));
  await expect(row(page, 3000)).toBeVisible();
  const top = async () => (await row(page, 3000).boundingBox())!.y;
  const before = await top();
  await capture.deliver(Array(500).fill(valid), { streams });
  await expect(page.locator(".tablefoot")).toContainText("of 4,500 packets");
  expect(await top()).toBeCloseTo(before, 0);

  await scroller(page).evaluate((element) => (element.scrollTop = 0));
  await expect(row(page, 4500)).toBeVisible();
  await capture.deliver([valid], { streams });
  await expect(row(page, 4501)).toBeVisible();

  // The oldest row can be reached.
  await scroller(page).evaluate((element) => (element.scrollTop = element.scrollHeight));
  await expect(row(page, 1)).toBeInViewport(WHOLE_ROW);
});

test("arrow keys move the selection and keep it in view", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver(Array(100).fill(valid), { streams: { valid: {} } });
  await scroller(page).focus();
  for (let index = 0; index < 40; index += 1) await page.keyboard.press("ArrowDown");
  await expect(row(page, 61)).toHaveAttribute("aria-selected", "true");
  await expect(row(page, 61)).toBeInViewport(WHOLE_ROW);
  await expect(inspector(page)).toContainText("# 61 ·");
  await page.keyboard.press("ArrowUp");
  await expect(inspector(page)).toContainText("# 62 ·");
});

test("a refused passive capture explains the permission and offers Direct UDP", async ({ page }, info) => {
  await open(page, { code: "PERMISSION_DENIED" });
  await page.getByLabel("Capture method").selectOption("PCAP");
  await page.getByLabel("Network interface").selectOption("en7");
  await page.getByRole("button", { name: "Start" }).click();
  await expect(status(page)).toHaveText("NO PERMISSION");
  await expect(page.locator('[data-status="PERMISSION_DENIED"]')).toContainText("/dev/bpf*");
  const [call] = await commands(page, "start_capture");
  expect(call!.args.request).toEqual({
    source: { provider: "PCAP", interface: "en7", filter: null, promiscuous: true },
    expectedRate: null,
  });
  await expect(page.locator(".statvalue")).toHaveText(["—", "—", "—", "—"]);
  await expectNoClippedControls(page);
  await screenshot(page, info, "permission-denied");

  await page.getByRole("button", { name: "Use Direct UDP" }).click();
  await expect(page.getByLabel("Capture method")).toHaveValue("DIRECT_UDP");
  await expect(status(page)).toHaveText("NOT CAPTURING");
});

test("an unplugged adapter and a missing link are shown as disconnected", async ({ page }, info) => {
  await open(page);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([valid], { streams: { valid: {} } });
  await expect(page.locator(".footer")).toContainText("en7 LINK UP");

  const setAdapters = (adapters: ReturnType<typeof adapter>[]) =>
    page.evaluate((adapters) => void (window.fakeNative.adapters = adapters), adapters);
  await setAdapters([adapter({ link: "DOWN" })]);
  await expect(status(page)).toHaveText("DISCONNECTED");
  await expect(page.locator(".footer")).toContainText("en7 LINK DOWN");
  await setAdapters([adapter()]);
  await expect(status(page)).toHaveText("CAPTURING");
  await setAdapters([]);
  await expect(status(page)).toHaveText("DISCONNECTED");
  await expect(page.locator(".footer")).toContainText("en7 LINK NOT PRESENT");
  await screenshot(page, info, "disconnected");

  // The capture itself can end for the same reason. It then has to be released.
  await capture.deliver([], {
    streams: { valid: {} },
    last: true,
    state: { state: "FAILED", error: { code: "INTERFACE_DOWN", name: "en7" } },
  });
  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  await expect(status(page)).toHaveText("DISCONNECTED");
  expect(await commands(page, "stop_capture")).toHaveLength(1);
});

test("a silent stream is stale, and its recovery is shown", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid], { streams: { valid: {} } });
  await capture.deliver([], {
    advanceMs: 3000,
    streams: {
      valid: { activity: "STALE", movement: "UNKNOWN", pps: 0, lastSeenAgeMs: 3200 },
    },
  });
  await expect(status(page)).toHaveText("STALE");
  await expect(page.locator('[data-status="STALE"]')).toContainText("3.2 s ago");
  await expect(stat(page, "Active streams")).toContainText("00/ 01");
  await expect(stat(page, /Packet rate/)).toContainText("last valid 3.2 s ago");
  await expect(page.locator(".device")).toContainText("Stale");
  await screenshot(page, info, "stale");

  await capture.deliver([valid], { streams: { valid: { activity: "RECOVERED" } } });
  await expect(status(page)).toHaveText("CAPTURING");
  await expect(page.locator(".device")).toContainText("Recovered");
});

test("drops, removed history and unlisted packets are separate counts", async ({ page }) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid], { streams: { valid: {} } });
  const footer = page.locator(".footer");
  await expect(footer).toContainText("KERNEL DROP —");
  await capture.deliver([valid], {
    streams: { valid: {} },
    omittedPackets: 4,
    stats: {
      queueDrops: 11,
      kernelDrops: 22,
      skippedFrames: { fragmented: 1, truncated: 2, malformed: 0, ipv6: 0, otherProtocol: 0 },
    },
  });
  for (const text of ["APP DROP 11", "KERNEL DROP 22", "HISTORY REMOVED 0", "SKIPPED FRAMES 3"]) {
    await expect(footer).toContainText(text);
  }
  await expect(page.locator(".tablefoot")).toContainText("4 measured but not listed");
});

test("refused settings are explained and start nothing", async ({ page }) => {
  await open(page);
  const startButton = page.getByRole("button", { name: "Start" });
  await startButton.hover();
  await expect(startButton).toHaveCSS("background-color", "rgb(142, 236, 204)");
  await startButton.click();
  await expect(page.getByRole("alert")).toContainText("UDP port from 1 to 65535");
  expect(await commands(page, "start_capture")).toEqual([]);

  await page.evaluate(() => {
    window.fakeNative.startError = {
      code: "BIND_FAILED",
      reason: "ADDRESS_IN_USE",
      osError: 48,
    };
  });
  await page.getByLabel("UDP port", { exact: true }).fill("45127");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("alert")).toContainText("already uses this UDP port");
  await expect(status(page)).toHaveText("FAILED");
});

test("panels are resized with mouse and keyboard, within limits, and remembered", async ({ page }) => {
  await open(page);
  const widths = async () => {
    const sidebar = await page.locator(".sidebar").boundingBox();
    return [sidebar!.width, (await inspector(page).boundingBox())!.width];
  };
  expect(await widths()).toEqual([206, 318]);

  const handle = page.getByRole("separator", { name: "Resize the inspector" });
  const box = (await handle.boundingBox())!;
  await page.mouse.move(box.x + 3, 400);
  await page.mouse.down();
  await page.mouse.move(box.x - 37, 400, { steps: 4 });
  await page.mouse.up();
  const dragged = (await widths())[1]!;
  expect(dragged).toBeGreaterThan(340);
  expect(dragged).toBeLessThan(370);

  await page.getByRole("separator", { name: "Resize the navigation panel" }).focus();
  await page.keyboard.press("ArrowRight");
  expect((await widths())[0]).toBe(222);

  await page.reload();
  expect(await widths()).toEqual([222, dragged]);

  await handle.focus();
  for (let index = 0; index < 30; index += 1) await page.keyboard.press("ArrowLeft");
  expect((await widths())[1]).toBeLessThanOrEqual(480);
  expect((await page.locator(".main").boundingBox())!.width).toBeGreaterThanOrEqual(640);
  await expectNoClippedControls(page);

  // The smallest window the app allows.
  await page.setViewportSize({ width: 1120, height: 700 });
  const mainWidth = async () => (await page.locator(".main").boundingBox())!.width;
  await expect.poll(mainWidth).toBeGreaterThanOrEqual(640);
  await expectNoClippedControls(page);
});

test("menus without a function are disabled", async ({ page }) => {
  await open(page);
  for (const name of ["Tracking pose", "Test generator", "Overview", "Network", "Sessions"]) {
    await expect(page.getByRole("button", { name })).toBeDisabled();
  }
  for (const name of ["Record", "Export"]) {
    await expect(page.getByRole("button", { name })).toBeDisabled();
  }
});
