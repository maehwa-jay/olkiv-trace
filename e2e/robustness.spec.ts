import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

const { valid, camera1 } = samples;
const status = (page: Page) => page.getByRole("status");
const badge = (page: Page) => page.getByTestId("demo-badge");
const mode = (page: Page, name: "LIVE" | "DEMO") =>
  page.locator(".modes").getByRole("button", { name });
const language = (page: Page) => page.locator("select.language");

test.beforeEach(async ({ page }) => {
  failOnErrors(page);
  // As in a debug build that is checked, so that the stores can be read.
  await page.addInitScript(() => void (window.traceCheck = { log: [] }));
});

/** Every store and everything that is kept, without the time of the last adapter list. */
const contents = (page: Page) =>
  page.evaluate(() => {
    const stores = window.traceCheck!.stores!();
    delete stores.useCapture.nicsReadAt;
    return { stores, stored: { ...localStorage, session: { ...sessionStorage } } };
  });

const everyCall = (page: Page) =>
  page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));

const screens = ["nav.network", "nav.diagnostics", "nav.generator", "nav.sessions", "nav.capture"] as const;
const openScreen = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name }).click();

test("Demo is always marked, and nothing of it is left in Live", async ({ page }, info) => {
  await open(page);
  await expect(badge(page)).toHaveCount(0);
  await expect.poll(async () => (await contents(page)).stores.useCapture.nics).not.toBeNull();
  const before = await contents(page);

  await mode(page, "DEMO").click();
  await expect(badge(page)).toHaveText("SIMULATED DATA");
  await expect(status(page)).toHaveText("NOT CAPTURING");
  await page.getByLabel("UDP port", { exact: true }).fill("45127");
  await page.getByRole("button", { name: "Start" }).click();
  await expect(status(page)).toHaveText("CAPTURING");
  await expect(page.locator(".device")).toHaveCount(2);
  await expect(page.locator(".tablefoot")).toContainText("demo");
  await page.locator("tr[data-seq]").first().dispatchEvent("mousedown", { button: 0 });
  await expectNoClippedControls(page);
  await screenshot(page, info, "demo");

  // What would touch a file, this Mac or the network is refused.
  await page.getByRole("button", { name: "Record" }).click();
  await expect(page.getByRole("alert")).toContainText("Not available in Demo");
  for (const screen of screens) {
    await openScreen(page, en[screen]);
    await expect(badge(page)).toBeVisible();
  }
  await openScreen(page, en["nav.network"]);
  await page.locator(".rowbtn").first().click();
  await expect(page.locator(".rowbtn").getByText("Simulated Ethernet")).toBeVisible();
  expect(new Set(await everyCall(page))).toEqual(new Set(["app_info", "diagnose"]));
  expect(JSON.stringify((await contents(page)).stores)).toContain("192.0.2.21");

  // The simulated capture still runs at the switch.
  await mode(page, "LIVE").click();
  await expect(badge(page)).toHaveCount(0);
  await expect(status(page)).toHaveText("NOT CAPTURING");
  await expect.poll(async () => (await contents(page)).stores.useCapture.nics).not.toBeNull();
  await page.waitForTimeout(500);
  expect(await contents(page)).toEqual(before);
  for (const screen of screens) {
    await openScreen(page, en[screen]);
    await expect(page.locator("body")).not.toContainText(/192\.0\.2\.|demo0|Simulated/i);
  }
  await expect(page.locator(".statvalue")).toHaveText(["—", "—", "—", "—"]);
});

test("a running Live capture cannot be lost to Demo, and Demo gets none of it", async ({ page }) => {
  await open(page);
  await start(page);
  await new Capture(page).deliver([valid], { streams: { valid: {} } });
  await expect(status(page)).toHaveText("CAPTURING");
  await expect(mode(page, "DEMO")).toBeDisabled();
  await page.getByRole("button", { name: "Stop" }).click();
  await mode(page, "DEMO").click();
  await expect(badge(page)).toBeVisible();
  await expect(page.locator(".statvalue")).toHaveText(["—", "—", "—", "—"]);
  expect(JSON.stringify((await contents(page)).stores)).not.toContain(valid.flow.src);
});

test("an adapter that is unplugged and returns needs no new start", async ({ page }) => {
  await open(page);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([valid], { streams: { valid: {} } });
  await expect(status(page)).toHaveText("CAPTURING");

  await setNative(page, { adapters: [] });
  await expect(status(page)).toHaveText("DISCONNECTED");
  const silent = { activity: "STALE", movement: "UNKNOWN", pps: 0, lastSeenAgeMs: 3000 } as const;
  await capture.deliver([], {
    advanceMs: 3000,
    streams: { valid: { ...silent, pose: null } },
    reception: { signal: "UDP_STOPPED", lastPacketAgeMs: 3000 },
  });
  await expect(status(page)).toHaveText("DISCONNECTED");
  await expect(page.locator('[data-status="DISCONNECTED"]')).toContainText("en7");
  await expect(page.getByTestId("live-state")).toHaveAttribute("data-state", "UDP_STOPPED");
  for (const value of await page.locator("[data-testid=live-pose] .pose strong").all()) {
    await expect(value).toHaveText("—");
  }

  // Connected again, but nothing arrives yet: that is another state.
  await setNative(page, { adapters: [adapter()] });
  await expect(status(page)).toHaveText("STALE");
  await capture.deliver([valid], { streams: { valid: { activity: "RECOVERED" } } });
  await expect(status(page)).toHaveText("CAPTURING");
  expect(await commands(page, "start_capture")).toHaveLength(1);
  expect(await commands(page, "stop_capture")).toHaveLength(0);
});

test("a restart keeps layout and language, and starts Live with nothing running", async ({ page }) => {
  await open(page);
  await language(page).selectOption("ko");
  const splitter = page.locator('.splitter[data-panel="sidebar"]');
  await splitter.focus();
  await page.keyboard.press("ArrowRight");
  const width = await splitter.getAttribute("aria-valuenow");
  expect(width).toBe("222");
  await mode(page, "DEMO").click();
  await expect(badge(page)).toHaveText(ko["mode.simulated"]);

  // The app always opens this address.
  await page.goto("about:blank");
  await page.goto("/");
  await expect(splitter).toHaveAttribute("aria-valuenow", width!);
  await expect(page.locator("html")).toHaveAttribute("lang", "ko");
  await expect(status(page)).toHaveText(ko["capture.IDLE"]);
  await expect(badge(page)).toHaveCount(0);
  const started = (await everyCall(page)).filter((command) => /start|apply|create/.test(command));
  expect(started).toEqual([]);
});

/** Texts on the page, also in tooltips, that are the English version of a message. */
const englishLeft = (page: Page) =>
  page.evaluate(
    (messages) => {
      const english = new Set(messages);
      const seen: string[] = [];
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) seen.push(walker.currentNode.textContent!);
      for (const element of document.querySelectorAll("[title], [aria-label], [placeholder]")) {
        for (const name of ["title", "aria-label", "placeholder"]) {
          seen.push(element.getAttribute(name) ?? "");
        }
      }
      return seen.map((text) => text.trim()).filter((text) => english.has(text));
    },
    Object.entries(en)
      .filter(([key, text]) => ko[key as keyof typeof ko] !== text)
      .map(([, text]) => text),
  );

test("every screen is Korean after the switch, and nothing is cut off", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid, camera1], { streams: { valid: {}, camera1: {} } });
  await page.locator("tr[data-seq]").first().dispatchEvent("mousedown", { button: 0 });
  expect(await englishLeft(page)).not.toEqual([]);

  // The capture and the selection stay as they are.
  await language(page).selectOption("ko");
  await expect(status(page)).toHaveText(ko["capture.CAPTURING"]);
  await expect(page.locator("tr.selected")).toHaveCount(1);
  for (const screen of screens) {
    await openScreen(page, ko[screen]);
    await expect(page.locator("h1")).toHaveText(/[가-힣]|Free-D/);
    expect(await englishLeft(page)).toEqual([]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `korean-${screen.slice(4)}`);
  }
  await openScreen(page, ko["nav.network"]);
  await page.locator(".rowbtn").first().click();
  for (const tab of await page.getByRole("tab").all()) {
    await tab.click();
    expect(await englishLeft(page)).toEqual([]);
    await expectNoClippedControls(page);
  }
  expect(await commands(page, "start_capture")).toHaveLength(1);
  await language(page).selectOption("en");
  await expect(page.locator("h1")).toHaveText(en["network.title"]);
});

test("every control is reached with the Tab key and shows the focus", async ({ page }, info) => {
  await open(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid, camera1], { streams: { valid: {}, camera1: {} } });

  for (const screen of screens) {
    await openScreen(page, en[screen]);
    await page.evaluate(() => (document.activeElement as HTMLElement).blur());
    const expected = await page.evaluate(() => {
      const all = document.querySelectorAll<HTMLElement>("button, input, select, a, [tabindex]");
      const usable = [...all].filter(
        (element) =>
          !element.matches(":disabled") &&
          element.tabIndex >= 0 &&
          element.getBoundingClientRect().width > 0,
      );
      usable.forEach((element, index) => (element.dataset.order = String(index)));
      return usable.length;
    });
    expect(expected).toBeGreaterThan(10);
    const reached = new Set<string>();
    for (let step = 0; step < expected + 5 && reached.size < expected; step++) {
      await page.keyboard.press("Tab");
      const focused = await page.evaluate(() => {
        const element = document.activeElement as HTMLElement;
        const visible = (shown: Element) => {
          const style = getComputedStyle(shown);
          return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1;
        };
        // The packet filter shows the focus on its frame, a splitter by its colour.
        const frame = element.closest(".filter");
        const splitter =
          element.matches(".splitter") &&
          getComputedStyle(element).backgroundColor === "rgb(114, 229, 190)";
        return {
          order: element.dataset.order,
          name: element.getAttribute("aria-label") ?? element.textContent,
          shown:
            visible(element) ||
            splitter ||
            (frame !== null && getComputedStyle(frame).borderColor === "rgb(114, 229, 190)"),
        };
      });
      if (focused.order === undefined) continue;
      expect(focused.shown, `${screen}: focus on ${focused.name}`).toBe(true);
      reached.add(focused.order);
    }
    expect(reached.size, screen).toBe(expected);
    await screenshot(page, info, `focus-${screen.slice(4)}`);
  }
});

test("a capture is started, paused and stopped with the keyboard alone", async ({ page }) => {
  await open(page);
  await page.getByLabel("UDP port", { exact: true }).focus();
  await page.keyboard.type("45127");
  await page.keyboard.press("Enter");
  const stop = page.getByRole("button", { name: "Stop" });
  await expect(stop).toBeEnabled();
  const pause = page.getByRole("button", { name: "Pause display" });
  await pause.focus();
  await page.keyboard.press("Space");
  await expect(page.getByRole("button", { name: "Resume display" })).toBeFocused();
  await stop.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Start" })).toBeVisible();
  expect(await commands(page, "stop_capture")).toHaveLength(1);
});
