import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { diagnoses } from "../src/lib/contracts.samples";
import type { Diagnosis } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

// Addendum S1 and S3. The rule for running work is tested in src/lib/overview.test.ts.

const texts = { en, ko };
const card = (page: Page, name: string) => page.getByTestId(`overview-${name}`);
const heading = (page: Page) => page.locator(".pageheading h1");
const nav = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name, exact: true });
const wifi = adapter({
  bsdName: "en0",
  hardwareName: "Wi-Fi",
  kind: "WIFI",
  speedBps: null,
  ipv4: [{ address: "192.0.2.40", prefix: 24 }],
  services: [
    {
      id: "wifi",
      name: "Wi-Fi",
      enabled: true,
      ipv4Method: "DHCP",
      staticIpv4: [],
      staticRouter: null,
    },
  ],
});

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`the app opens on the overview (${language})`, async ({ page }, info) => {
    const text = texts[language];
    await open(page, null, [adapter(), wifi], "overview");
    if (language === "ko") await page.locator("select.language").selectOption("ko");
    await expect(heading(page)).toHaveText(text["overview.title"]);
    await expect(nav(page, text["nav.overview"])).toHaveAttribute("aria-current", "page");

    const rows = card(page, "adapters").locator("tbody tr");
    await expect(rows).toHaveCount(2);
    await expect(rows.nth(0)).toHaveAttribute("data-link", "UP");
    await expect(rows.nth(0)).toContainText("en7");
    await expect(rows.nth(1)).toContainText("192.0.2.40/24");
    await expect(rows.nth(1)).toContainText(text["method.DHCP"]);
    await expect(card(page, "activities")).toContainText(text["overview.idle"]);
    await expect(card(page, "events")).toContainText(text["overview.noEvents"]);
    // No inspector: the screen uses the whole width.
    await expect(page.locator(".inspector")).toHaveCount(0);
    await expect(page.locator('.splitter[data-panel="inspector"]')).toHaveCount(0);
    await expectNoClippedControls(page);
    await screenshot(page, info, `overview-${language}`);
  });
}

test("an adapter that is lost and comes back shows on the overview", async ({ page }) => {
  await open(page, null, [adapter()], "overview");
  const row = card(page, "adapters").locator("tbody tr").first();
  await expect(row).toHaveAttribute("data-link", "UP");
  await setNative(page, { adapters: [adapter({ link: "DOWN" })] });
  await expect(row).toHaveAttribute("data-link", "DOWN", { timeout: 6_000 });
  await expect(row).toContainText("DOWN");
  await setNative(page, { adapters: [adapter({ present: false })] });
  await expect(row).toHaveAttribute("data-link", "ABSENT", { timeout: 6_000 });
  await expect(row).toContainText("NOT PRESENT");
  await setNative(page, { adapters: [adapter()] });
  await expect(row).toHaveAttribute("data-link", "UP", { timeout: 6_000 });
});

test("the six checks are the judgment of Rust, and unknown is not shown as passed", async ({
  page,
}) => {
  await open(page, null, [adapter()], "overview");
  const stages = card(page, "stages").locator("li[data-stage]");
  await expect(stages).toHaveCount(6);
  const nothing = diagnoses.nothing.diagnosis as Diagnosis;
  const results = await stages.evaluateAll((items) =>
    items.map((item) => (item as HTMLElement).dataset.result),
  );
  expect(results).toEqual(nothing.stages.map(({ status }) => status));
  for (const { stage, status } of nothing.stages) {
    if (status === "UNKNOWN") {
      await expect(card(page, "stages").locator(`li[data-stage="${stage}"]`)).toContainText(
        "Unknown",
      );
    }
  }
  // The same answer that the diagnostics screen gets.
  const receiving = diagnoses.receiving.diagnosis as Diagnosis;
  await setNative(page, { diagnosis: receiving });
  await expect
    .poll(() =>
      stages.evaluateAll((items) => items.map((item) => (item as HTMLElement).dataset.result)),
    )
    .toEqual(receiving.stages.map(({ status }) => status));
  await expect(page.getByTestId("overview-focus")).toContainText(
    receiving.focus ? en[`stage.${receiving.focus}`] : en["diagnostics.done"],
  );
  expect((await commands(page, "diagnose")).length).toBeGreaterThan(0);
});

test("a running capture and its events show, and each card leads to its screen", async ({
  page,
}) => {
  await open(page, null, [adapter()]);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { advanceMs: 1_000, streams: { valid: {} } });
  await nav(page, "Overview").click();

  const running = card(page, "activities").locator("li[data-activity]");
  await expect(running).toHaveCount(1);
  await expect(running).toHaveAttribute("data-activity", "CAPTURE");
  await expect(running).toContainText("CAPTURING");
  const events = card(page, "events").locator("li");
  await expect(events.first()).toContainText("Valid D1");
  await expect(events.last()).toContainText("Capture started");

  await running.getByRole("button").click();
  await expect(heading(page)).toHaveText("Free-D capture");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await nav(page, "Overview").click();
  await expect(card(page, "activities")).toContainText("Nothing is running.");

  for (const [name, title] of [
    ["adapters", en["network.title"]],
    ["stages", en["diagnostics.title"]],
    ["events", en["diagnostics.title"]],
  ] as const) {
    await nav(page, "Overview").click();
    await card(page, name).locator(".panelhead button").click();
    await expect(heading(page)).toHaveText(title);
  }
  // The events card opens the event log under the stages.
  await expect(page.locator("tr[data-code]").first()).toBeVisible();
});

test("only the five newest events are listed", async ({ page }) => {
  await open(page, null, [adapter()]);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { advanceMs: 1_000, streams: { valid: {} } });
  await capture.deliver([samples.badChecksum], {
    advanceMs: 1_000,
    streams: { valid: { checksumErrors: 1 } },
  });
  await setNative(page, { adapters: [adapter({ link: "DOWN" })] });
  await page.waitForTimeout(2_500);
  await setNative(page, { adapters: [adapter()] });
  await nav(page, "Overview").click();
  const events = card(page, "events").locator("li");
  await expect.poll(() => events.count(), { timeout: 6_000 }).toBe(5);
  await expect(events.last()).not.toContainText("Capture started");
});
