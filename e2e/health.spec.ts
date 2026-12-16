import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, open, samples, setNative, start } from "./native";

// Every count here is invented, and the native side is a fake. Rust tests the counters.

const texts = { en, ko };
type Text = typeof en;
const { valid } = samples;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const row = (page: Page, name: string) => page.locator(`[data-row="${name}"] dd`);
const steps = (page: Page) => page.getByTestId("health-steps").locator("li");
const kernel = { linkType: "ETHERNET", snaplen: 262_144, clock: "KERNEL" } as const;

async function openHealth(page: Page, language: keyof typeof texts = "en"): Promise<Text> {
  if (language === "ko") await page.locator('select:has(option[value="ko"])').selectOption("ko");
  const text = texts[language];
  await page.getByRole("tab", { name: text["inspector.tab.HEALTH"] }).click();
  return text;
}

async function startPassive(page: Page, text: Text, port: string) {
  await page.getByLabel(text["toolbar.provider"], { exact: true }).selectOption("PCAP");
  await page.getByLabel(text["toolbar.interface"], { exact: true }).selectOption("en7");
  await page.locator(".toolbar input.port").fill(port);
  await button(page, text["toolbar.start"]).click();
}

/** The steps as the user reads them, in their order. */
const expectSteps = (page: Page, text: Text, names: string[]) =>
  expect(steps(page)).toHaveText(names.map((name) => text[`step.${name}` as keyof Text]));

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`a passive capture shows its setup and every loss (${language})`, async ({ page }, info) => {
    await open(page);
    const text = await openHealth(page, language);
    await startPassive(page, text, "45127");
    await button(page, text["toolbar.stop"]).waitFor();
    // Starting does not lead away from here.
    await expect(page.getByTestId("health")).toBeVisible();
    await page.getByLabel(text["diagnostics.point"]).selectOption("MIRROR_PORT");

    const skippedFrames = { fragmented: 1, truncated: 2, malformed: 3, ipv6: 4, otherProtocol: 5 };
    const stats = { kernelDrops: 12, queueDrops: 3, skippedFrames };
    await new Capture(page).deliver([valid], {
      streams: { valid: {} },
      stats,
      omittedPackets: 40,
      source: kernel,
    });
    await expect(row(page, "method")).toHaveText(text["mode.PCAP"]);
    await expect(row(page, "interface")).toHaveText("en7");
    await expect(row(page, "filter")).toHaveText("udp port 45127");
    await expect(row(page, "linkType")).toHaveText(text["linkType.ETHERNET"]);
    await expect(row(page, "snaplen")).toContainText("262,144");
    await expect(row(page, "clock")).toHaveText(text["clock.KERNEL"]);
    await expect(row(page, "permission")).toHaveText(text["permission.GRANTED"]);
    const counts = { received: "1", kernelDrops: "12", queueDrops: "3", evicted: "0", omitted: "40" };
    for (const [name, value] of Object.entries(counts)) {
      await expect(row(page, name)).toHaveText(value);
    }
    for (const [reason, value] of Object.entries(skippedFrames)) {
      await expect(row(page, reason)).toHaveText(String(value));
    }
    await expect(steps(page)).toHaveCount(0);
    await expect(page.getByLabel(text["diagnostics.point"])).toHaveValue("MIRROR_PORT");
    await expectNoClippedControls(page);
    await screenshot(page, info, `health-passive-${language}`);
    await row(page, "otherProtocol").scrollIntoViewIfNeeded();
    await screenshot(page, info, `health-passive-counters-${language}`);
  });

  test(`Direct UDP says unknown and never zero (${language})`, async ({ page }, info) => {
    await open(page);
    const text = await openHealth(page, language);
    // Before any capture there are neither counts nor unknowns.
    await expectSteps(page, text, ["START_CAPTURE"]);
    for (const name of ["kernelDrops", "received", "evicted", "ipv6", "clock"]) {
      await expect(row(page, name)).toHaveText("—");
    }
    await page.locator(".toolbar input.port").fill("45127");
    await button(page, text["toolbar.start"]).click();
    await button(page, text["toolbar.stop"]).waitFor();
    await new Capture(page).deliver([]);
    await expect(row(page, "received")).toHaveText("0");
    await expect(row(page, "queueDrops")).toHaveText("0");
    for (const name of ["kernelDrops", "fragmented", "truncated", "malformed", "ipv6", "otherProtocol"]) {
      await expect(row(page, name)).toHaveText(text.unknown);
    }
    await expect(page.getByTestId("health")).toContainText(text["health.kernelUnknown"]);
    await expect(row(page, "listen")).toHaveText("0.0.0.0:45127");
    await expect(row(page, "linkType")).toHaveText(text["health.payloadOnly"]);
    await expect(row(page, "permission")).toHaveText(text["permission.NOT_NEEDED"]);
    await expectSteps(page, text, [
      "KEEP_WAITING",
      "CHECK_SENDER_OUTPUT",
      "SEND_TO_THIS_MAC",
      "CHECK_FIREWALL",
    ]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `health-waiting-${language}`);
  });

  test(`a refused permission is explained in order (${language})`, async ({ page }, info) => {
    await open(page, { code: "PERMISSION_DENIED" });
    const text = await openHealth(page, language);
    await startPassive(page, text, "");
    await expect(row(page, "permission")).toHaveText(text["permission.REFUSED"]);
    await expectSteps(page, text, ["GRANT_CAPTURE_ACCESS", "USE_DIRECT_UDP"]);
    await expect(row(page, "filter")).toHaveText(text["health.allUdp"]);
    await expect(row(page, "kernelDrops")).toHaveText("—");
    await expectNoClippedControls(page);
    await screenshot(page, info, `health-permission-${language}`);
  });
}

test("a silent passive capture points to the mirror port until one is stated", async ({ page }) => {
  await open(page);
  await openHealth(page);
  await startPassive(page, en, "45127");
  await button(page, "Stop").waitFor();
  await new Capture(page).deliver([], { source: kernel });
  await expectSteps(page, en, [
    "KEEP_WAITING",
    "USE_MIRROR_OR_TAP",
    "CHECK_SENDER_OUTPUT",
    "CHECK_PORT_FILTER",
  ]);
  await page.getByLabel(en["diagnostics.point"]).selectOption("TAP");
  await expectSteps(page, en, ["KEEP_WAITING", "CHECK_SENDER_OUTPUT", "CHECK_PORT_FILTER"]);
});

test("an adapter that goes away is named, and the counts stay", async ({ page }, info) => {
  await open(page);
  await openHealth(page);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([valid, valid], { streams: { valid: {} } });
  await expect(steps(page)).toHaveCount(0);
  await setNative(page, { adapters: [adapter({ present: false, bsdName: "en7" })] });
  await expectSteps(page, en, ["CONNECT_ADAPTER", "CHECK_CABLE", "START_CAPTURE"]);
  await expect(page.locator('[data-status="DISCONNECTED"]')).toContainText("en7");
  await expect(row(page, "received")).toHaveText("2");
  await screenshot(page, info, "health-disconnected");
});

test("the counts go on while the display is paused", async ({ page }) => {
  await open(page);
  await openHealth(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([valid], { streams: { valid: {} } });
  await button(page, "Pause display").click();
  await capture.deliver([valid], { streams: { valid: {} }, stats: { queueDrops: 5 } });
  await expect(row(page, "received")).toHaveText("2");
  await expect(row(page, "queueDrops")).toHaveText("5");
});
