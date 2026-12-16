import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import {
  comparisonReports,
  generatorPlans,
  generatorStates,
  importCandidates,
  neighbors,
  pingOffer,
  pingReports,
  routeAnswers,
  routes,
  tcpOffer,
  tcpReports,
} from "../src/lib/contracts.samples";
import type {
  ComparisonReport,
  GeneratorStatus,
  PingReport,
  RouteAnswer,
  TcpReport,
} from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { englishLeft, expectFocusEverywhere, expectNoClippedControls, failOnErrors } from "./checks";
import { Capture, commands, open, samples, setNative, start } from "./native";

// The functions of v0.2 next to each other and next to those of v0.1.0. All values are
// invented, and the native side is a fake.

const texts = { en, ko };
type Text = typeof en;
const [running, requested] = generatorStates as GeneratorStatus[];
const ping: PingReport = { ...(pingReports as PingReport[])[1]!, state: "RUNNING" };
const badge = (page: Page) => page.getByTestId("demo-badge");
const banner = (page: Page) => page.getByTestId("sending");
const mode = (page: Page, name: "LIVE" | "DEMO") =>
  page.locator(".modes").getByRole("button", { name });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const tab = (page: Page, name: string) => page.getByRole("tab", { name, exact: true }).click();
const openScreen = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name }).click();
const names = async (page: Page) =>
  new Set(await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command)));
const stores = (page: Page) => page.evaluate(() => JSON.stringify(window.traceCheck!.stores!()));

test.beforeEach(async ({ page }) => {
  failOnErrors(page);
  await page.addInitScript(() => void (window.traceCheck = { log: [] }));
});

const native = (page: Page) =>
  setNative(page, {
    routes,
    neighbors,
    route: (routeAnswers as RouteAnswer[])[0]!,
    pingOffer,
    ping,
    tcpOffer,
    tcp: (tcpReports as TcpReport[])[1]!,
    comparison: (comparisonReports as ComparisonReport[])[0]!,
    importPreview: importCandidates,
    generatorPlan: generatorPlans[0]!,
    generatorStart: running!,
    generatorStatus: running!,
    generatorStop: requested!,
  });

/** Fills in the form of the generator and asks for its plan. */
async function planSignal(page: Page, text: Text = en) {
  await openScreen(page, text["nav.generator"]);
  const form = page.locator(".generator form");
  await form.getByLabel(text["generator.source"]).selectOption("2.0.0.10");
  await form.getByLabel(text["generator.destination"]).fill("2.0.0.5");
  await form.getByLabel(text["signal.PORT"]).fill("20000");
  await button(page, text["generator.check"]).click();
}

async function startSignal(page: Page, text: Text = en) {
  await planSignal(page, text);
  await page.locator(".route-approval input").check();
  await page.locator(".approval .toolbtn.primary").click();
  await banner(page).waitFor();
}

async function checkReach(page: Page, kind: "Ping" | "Tcp", text: Text = en) {
  await openScreen(page, text["nav.network"]);
  await page.locator('tr[data-adapter="en7"] .rowbtn').click();
  await tab(page, text["reach.title"]);
  await page.getByLabel(text["reach.target"]).fill("2.0.0.5");
  await page.getByLabel(text["reach.ports"]).fill("80");
  await button(page, text[`reach.check${kind}`]).click();
}

test("capture, signal and ping run together, and each ends alone", async ({ page }) => {
  await open(page);
  await native(page);
  await start(page);
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await startSignal(page);
  await checkReach(page, "Ping");
  await page.locator(".approval .toolbtn.primary").click();
  const state = page.getByTestId("reach-state");
  await expect(state).toHaveText(en["reach.RUNNING"]);
  await expect(page.getByRole("status")).toHaveText("CAPTURING");
  await expect(banner(page)).toBeVisible();

  await banner(page).getByRole("button").click();
  await expect(banner(page)).toHaveCount(0);
  await expect(state).toHaveText(en["reach.RUNNING"]);
  await button(page, en["reach.stopPing"]).click();
  await expect(state).toHaveText(en["scan.CANCELLED"]);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await expect(page.getByRole("status")).toHaveText("CAPTURING");
  for (const name of ["start_capture", "start_generator", "start_scan"]) {
    expect(await commands(page, name), name).toHaveLength(1);
  }
});

test("a running ping cannot be lost to Demo", async ({ page }) => {
  await open(page);
  await native(page);
  await checkReach(page, "Ping");
  await expect(mode(page, "DEMO")).toBeEnabled();
  await page.locator(".approval .toolbtn.primary").click();
  await expect(page.getByTestId("reach-state")).toHaveText(en["reach.RUNNING"]);
  await expect(mode(page, "DEMO")).toBeDisabled();
  await button(page, en["reach.stopPing"]).click();
  await expect(mode(page, "DEMO")).toBeEnabled();
});

test("Demo has none of the new functions, and gets no value of Live", async ({ page }) => {
  await open(page);
  await native(page);
  // Real values first: a ping, the routes, a snapshot and a signal.
  await checkReach(page, "Ping");
  await page.locator(".approval .toolbtn.primary").click();
  await button(page, en["reach.stopPing"]).click();
  await tab(page, en["routes.title"]);
  await expect(page.getByRole("region", { name: en["routes.table"] }).locator("tbody tr")).toHaveCount(7);
  await tab(page, en["snapshots.title"]);
  await page.getByRole("textbox", { name: en["snapshots.name"] }).fill("Real site");
  await button(page, en["snapshots.take"]).click();
  await startSignal(page);
  await banner(page).getByRole("button").click();
  await expect(banner(page)).toHaveCount(0);
  const live = ["Real site", "2.0.0.5", "utun4"];
  for (const value of live) expect(await stores(page)).toContain(value);

  await mode(page, "DEMO").click();
  await expect(badge(page)).toBeVisible();
  await page.getByText("v0.0.0-test").waitFor();
  for (const value of live) expect(await stores(page)).not.toContain(value);

  const refused = page.getByText(/Not available in Demo/);
  await openScreen(page, en["nav.generator"]);
  const form = page.locator(".generator form");
  await form.getByLabel(en["generator.source"]).selectOption("127.0.0.1");
  await form.getByLabel(en["generator.destination"]).fill("127.0.0.1");
  await form.getByLabel(en["signal.PORT"]).fill("20000");
  await button(page, en["generator.check"]).click();
  await expect(refused).toBeVisible();
  await openScreen(page, en["nav.network"]);
  await page.locator(".rowbtn").first().click();
  await tab(page, en["reach.title"]);
  await page.getByLabel(en["reach.target"]).fill("192.0.2.21");
  await page.getByLabel(en["reach.ports"]).fill("80");
  for (const check of ["reach.checkPing", "reach.checkTcp"] as const) {
    await button(page, en[check]).click();
    await expect(refused).toBeVisible();
  }
  await tab(page, en["routes.title"]);
  await page.getByLabel(en["lookup.target"]).fill("192.0.2.21");
  await button(page, en["lookup.ask"]).click();
  await expect(refused).toBeVisible();
  await tab(page, en["snapshots.title"]);
  await page.getByRole("textbox", { name: en["snapshots.name"] }).fill("Simulated site");
  await button(page, en["snapshots.take"]).click();
  await expect(refused).toBeVisible();
  await tab(page, en["profiles.title"]);
  await page
    .getByTestId("profile-file")
    .setInputFiles({ name: "a.json", mimeType: "application/json", buffer: Buffer.from("{}") });
  await expect(refused).toBeVisible();
  const asked = await names(page);
  asked.delete("diagnose");
  expect(asked).toEqual(new Set(["app_info"]));

  await mode(page, "LIVE").click();
  await expect(badge(page)).toHaveCount(0);
  await page.getByText("v0.0.0-test").waitFor();
  expect(await stores(page)).not.toMatch(/192\.0\.2\.|demo0|Simulated/);
  await page.waitForTimeout(700);
  const back = await names(page);
  expect([...back].filter((name) => /^(start|plan|offer|take|import)/.test(name))).toEqual([]);
});

/** Opens the new functions one after another, each with something to show. */
async function eachNewState(page: Page, text: Text, look: (name: string) => Promise<void>) {
  await native(page);
  await start(page);
  await new Capture(page).deliver([samples.valid], { streams: { valid: {} } });
  if (text === ko) await page.locator("select.language").selectOption("ko");
  await tab(page, text["inspector.tab.HEALTH"]);
  await look("health");
  await planSignal(page, text);
  await page.locator(".route-approval input").check();
  await look("signal plan");
  await page.locator(".approval .toolbtn.primary").click();
  await banner(page).waitFor();
  await look("signal");
  await checkReach(page, "Ping", text);
  await page.getByTestId("approval-target").waitFor();
  await look("ping approval");
  await page.locator(".approval .toolbtn.primary").click();
  await page.getByTestId("reach-state").waitFor();
  await look("ping");
  await button(page, text["reach.stopPing"]).click();
  await button(page, text["reach.checkTcp"]).click();
  await look("TCP approval");
  await page.locator(".approval .toolbtn.primary").click();
  await page.locator('tr[data-port="80"] .cell-tag').waitFor();
  await look("TCP");
  await tab(page, text["routes.title"]);
  await page.getByLabel(text["lookup.target"]).fill("192.0.2.1");
  await button(page, text["lookup.ask"]).click();
  await page.getByTestId("lookup-answer").waitFor();
  await look("routes");
  await tab(page, text["snapshots.title"]);
  await page.getByRole("textbox", { name: text["snapshots.name"] }).fill("A");
  await button(page, text["snapshots.take"]).click();
  await page.locator("[data-snapshot]").waitFor();
  await page.locator(".compare select").first().selectOption("1");
  await button(page, text["snapshots.compare"]).click();
  await page.getByTestId("comparison").waitFor();
  await look("snapshots");
  await tab(page, text["profiles.title"]);
  await look("profiles");
  await page
    .getByTestId("profile-file")
    .setInputFiles({ name: "a.json", mimeType: "application/json", buffer: Buffer.from("{}") });
  await page.getByTestId("import-summary").waitFor();
  await look("import");
  await banner(page).getByRole("button").click();
  await openScreen(page, text["nav.generator"]);
  await page.getByTestId("signal-ended").waitFor();
  await look("signal ended");
}

test("no English text is left in the new functions in Korean", async ({ page }) => {
  await open(page);
  let looked = 0;
  // One of these profiles is called like the English title of a panel.
  const typed = importCandidates.map(({ profile }) => profile.name);
  await eachNewState(page, texts.ko, async (name) => {
    const left = (await englishLeft(page)).filter((text) => !typed.includes(text));
    expect(left, name).toEqual([]);
    await expectNoClippedControls(page);
    looked += 1;
  });
  expect(looked).toBe(12);
  // The search does find English texts, also those with a value in them.
  await page.locator("select.language").selectOption("en");
  const found = (await englishLeft(page)).join("\n");
  expect(found).toContain(en["generator.offNote"]);
  expect(found).toMatch(/\d of [\d,]+ planned/);
});

test("every control of the new functions is reached with the Tab key", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await eachNewState(page, texts.en, async (name) => {
    expect(await expectFocusEverywhere(page, name)).toBeGreaterThan(10);
  });
});

test("a signal and a ping are started and stopped with the keyboard alone", async ({ page }) => {
  await open(page);
  await native(page);
  await planSignal(page);
  await page.locator(".route-approval input").focus();
  // Without the statement, the button cannot take the focus.
  await page.keyboard.press("Space");
  await page.keyboard.press("Tab");
  await expect(page.locator(".approval .toolbtn.primary")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(banner(page)).toBeVisible();
  await banner(page).getByRole("button").focus();
  await page.keyboard.press("Enter");
  await expect(banner(page)).toHaveCount(0);
  expect(await commands(page, "stop_generator")).toHaveLength(1);

  await openScreen(page, en["nav.network"]);
  await page.locator('tr[data-adapter="en7"] .rowbtn').focus();
  await page.keyboard.press("Enter");
  await tab(page, en["reach.title"]);
  await page.getByLabel(en["reach.target"]).focus();
  await page.keyboard.type("2.0.0.5");
  await page.keyboard.press("Enter");
  // Enter in the form only asks. The approval is a step of its own.
  await expect(page.getByTestId("approval-target")).toBeVisible();
  expect(await commands(page, "start_scan")).toEqual([]);
  await page.locator(".approval .toolbtn.primary").focus();
  await page.keyboard.press("Enter");
  await button(page, en["reach.stopPing"]).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("reach-state")).toHaveText(en["scan.CANCELLED"]);
});
