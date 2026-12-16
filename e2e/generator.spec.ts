import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { generatorPlans, generatorStates, relayStates } from "../src/lib/contracts.samples";
import type { GeneratorPlan, GeneratorStatus, RelayStatus } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

// The native side is a fake, so nothing here can send. The plan and the states were
// written by Rust.

const texts = { en, ko };
type Language = keyof typeof texts;
const adapters = [
  adapter({
    bsdName: "en8",
    hardwareName: "Thunderbolt LAN",
    fingerprint: "ethernet/02:00:00:00:00:02",
    ipv4: [{ address: "2.0.0.53", prefix: 24 }],
  }),
];
const generatorPlan: GeneratorPlan = generatorPlans[0]!;
const states = generatorStates as GeneratorStatus[];
const [running, requested] = states;
const lost = states.find((status) => status.state === "STOPPED" && status.reason.code === "PATH_LOST")!;
const statement = /is neither in a robot control network nor in a network that is on air/;

const main = (page: Page) => page.locator(".main");
const banner = (page: Page) => page.getByTestId("sending");
const calls = async (page: Page, name: string) =>
  (await commands(page, name)).map(({ args }) => args);

async function openGenerator(page: Page, language: Language = "en") {
  if (language === "ko") await page.locator("select.language").selectOption("ko");
  await page
    .locator(".nav")
    .getByRole("button", { name: texts[language]["nav.generator"] })
    .click();
}

async function fill(page: Page, language: Language = "en") {
  const text = texts[language];
  const field = (name: keyof typeof en) => main(page).getByLabel(text[name]);
  await field("generator.source").selectOption("2.0.0.53");
  await field("generator.destination").fill("2.0.0.5");
  await field("signal.PORT").fill("20000");
  await field("signal.CAMERA_ID").fill("7");
  await field("signal.RATE").fill("59.94");
  await field("generator.kind").selectOption("AXIS");
  await field("signal.TRAVEL").fill("-20.5");
}

const check = (page: Page, language: Language = "en") =>
  page.getByRole("button", { name: texts[language]["generator.check"] }).click();
const send = (page: Page) => page.locator(".approval .toolbtn.primary");

async function startSignal(page: Page) {
  await setNative(page, {
    generatorPlan,
    generatorStart: running!,
    generatorStatus: running!,
  });
  await openGenerator(page);
  await fill(page);
  await check(page);
  await page.getByLabel(statement).check();
  await send(page).click();
  await banner(page).waitFor();
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  const text = texts[language];

  test(`a signal is off and empty until it was confirmed (${language})`, async ({ page }, info) => {
    await open(page, null, adapters);
    await openGenerator(page, language);
    const empty = ["generator.source", "generator.destination", "signal.PORT"] as const;
    for (const name of empty) await expect(main(page).getByLabel(text[name])).toHaveValue("");
    await expect(main(page).getByLabel(text["signal.SECONDS"])).toHaveValue("60");
    await expect(main(page)).toContainText(text["generator.markNote"]);
    await expect(banner(page)).toHaveCount(0);
    await fill(page, language);
    await expectNoClippedControls(page);
    await screenshot(page, info, `form-${language}`);
    expect(await calls(page, "plan_generator")).toEqual([]);

    await setNative(page, {
      generatorPlan,
      generatorStart: { ...running!, sent: 0, skipped: 0 },
      generatorStatus: running!,
    });
    await check(page, language);
    await expect(page.getByTestId("signal-path").locator("dd")).toHaveText([
      "2.0.0.5:20000",
      "2.0.0.53",
      "en8 · Thunderbolt LAN",
    ]);
    await expect(page.getByTestId("signal-values").locator("dd").first()).toHaveText("7");
    const warnings = page.getByTestId("warnings");
    for (const name of ["control", "mark", "receipt", "ends"] as const) {
      await expect(warnings).toContainText(text[`generator.warning.${name}`]);
    }
    // The button needs the statement about the network first.
    await expect(send(page)).toBeDisabled();
    await expect(page.getByTestId("camera-in-use")).toHaveCount(0);
    await expectNoClippedControls(page);
    await screenshot(page, info, `confirm-${language}`);
    expect(await calls(page, "start_generator")).toEqual([]);

    await page.locator(".route-approval input").check();
    await send(page).click();
    expect(await calls(page, "start_generator")).toEqual([{ token: generatorPlan.token }]);
    await expect(banner(page)).toContainText(text["generator.sending"]);
    await expect(banner(page)).toContainText("2.0.0.5:20000");
    await expect(page.getByTestId("signal-counters").locator("dd")).toHaveText([
      /718.*3,597|3,597.*718/,
      "0",
      "2",
    ]);
    await expect(main(page)).toContainText(text["generator.receiptNote"]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `sending-${language}`);

    // On every screen, with a button that stops it.
    for (const name of ["nav.network", "nav.diagnostics", "nav.sessions", "nav.capture"] as const) {
      await page.locator(".nav").getByRole("button", { name: text[name] }).click();
      await expect(banner(page)).toContainText(text["generator.sending"]);
      await expect(banner(page).getByRole("button")).toBeEnabled();
      await expectNoClippedControls(page);
    }
    await screenshot(page, info, `banner-${language}`);
    await setNative(page, { generatorStop: requested! });
    await banner(page).getByRole("button", { name: text["generator.stop"] }).click();
    await expect(banner(page)).toHaveCount(0);
    expect(await calls(page, "stop_generator")).toHaveLength(1);
    await openGenerator(page, language);
    await expect(page.getByTestId("signal-ended")).toHaveText(text["generatorStop.REQUESTED"]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `ended-${language}`);
    expect(await calls(page, "start_generator")).toHaveLength(1);
  });
}

test("the typed values reach the native side as numbers", async ({ page }) => {
  await open(page, null, adapters);
  await openGenerator(page);
  await fill(page);
  await check(page);
  const [request] = await calls(page, "plan_generator");
  expect(request).toEqual({
    request: {
      source: "2.0.0.53",
      destination: "2.0.0.5",
      destinationPort: 20000,
      signal: {
        cameraId: 7,
        panDeg: 0,
        tiltDeg: 0,
        rollDeg: 0,
        xMm: 0,
        yMm: 0,
        zMm: 0,
        zoomRaw: 0,
        focusRaw: 0,
        pattern: { kind: "AXIS", axis: "PAN", travel: -20.5, periodSeconds: 4 },
        rate: 59.94,
        seconds: 60,
      },
    },
  });
});

test("refusals are explained, and nothing starts", async ({ page }, info) => {
  await open(page, null, adapters);
  await openGenerator(page);
  await fill(page);
  const alert = main(page).getByRole("alert");
  const refusals = [
    [{ code: "NOT_UNICAST", field: "DESTINATION" }, "Broadcast, multicast"],
    [{ code: "OUTSIDE_SUBNET" }, "through a router"],
    [{ code: "VALUE_OUT_OF_RANGE", field: "PAN" }, "Pan"],
    [{ code: "INVALID_RATE" }, "between 1 and 120"],
    [{ code: "RELAY_RUNNING" }, "Stop it before you send"],
  ] as const;
  for (const [generatorPlan, text] of refusals) {
    await setNative(page, { generatorPlan });
    await check(page);
    await expect(alert).toContainText(text);
  }
  await screenshot(page, info, "refused");
  await main(page).getByLabel("Tilt (°)", { exact: true }).fill("1,5");
  await check(page);
  await expect(alert).toContainText("Not a valid number: Tilt");
  expect(await calls(page, "plan_generator")).toHaveLength(refusals.length);
  expect(await calls(page, "start_generator")).toEqual([]);
});

test("a signal that lost its path says why and does not start again", async ({ page }, info) => {
  await open(page, null, adapters);
  await startSignal(page);
  await setNative(page, { generatorStatus: lost });
  await expect(banner(page)).toHaveCount(0);
  await expect(page.getByTestId("signal-ended")).toContainText("stays off until you start it again");
  await screenshot(page, info, "lost");
  await page.waitForTimeout(1200);
  expect(await calls(page, "start_generator")).toHaveLength(1);
});

test("the same camera ID in the capture is named before the start", async ({ page }, info) => {
  await open(page, null, adapters);
  await start(page);
  await new Capture(page).deliver([samples.valid], { streams: { valid: {} } });
  await setNative(page, { generatorPlan });
  await openGenerator(page);
  await fill(page);
  await check(page);
  await expect(page.getByTestId("camera-in-use")).toContainText("CAM 07");
  await expect(page.getByTestId("camera-in-use")).toContainText(samples.valid.flow.src);
  await expectNoClippedControls(page);
  await screenshot(page, info, "camera-in-use");
});

test("only packets that this Mac has sent are marked as a test signal", async ({ page }, info) => {
  await open(page, null, adapters);
  const { src } = samples.valid.flow;
  const [source, port] = src.split(":") as [string, string];
  // The packets of the fake capture begin at this time.
  const own = {
    ...running!,
    path: { ...running!.path, source },
    sourcePort: Number(port),
    startedUnixMicros: Date.UTC(2026, 0, 2, 3, 4, 5) * 1000,
  };
  await setNative(page, { generatorPlan, generatorStart: own, generatorStatus: own });
  await openGenerator(page);
  await fill(page);
  await check(page);
  await page.getByLabel(statement).check();
  await send(page).click();
  await banner(page).waitFor();
  await page.locator(".nav").getByRole("button", { name: en["nav.capture"] }).click();
  await start(page);
  await new Capture(page).deliver([samples.valid, samples.camera1], {
    streams: { valid: {}, camera1: {} },
  });
  const rows = page.locator(".packets tr[data-seq]");
  await expect(rows).toHaveCount(2);
  await expect(rows.filter({ hasText: src }).locator(".cell-tag")).toHaveText("TEST D1");
  await expect(
    rows.filter({ hasText: samples.camera1.flow.src }).locator(".cell-tag"),
  ).not.toHaveText("TEST D1");
  await expect(page.locator(".device", { hasText: "Test signal of this Mac" })).toHaveCount(1);
  await expectNoClippedControls(page);
  await rows.filter({ hasText: src }).dispatchEvent("mousedown", { button: 0 });
  await expect(page.locator(".inspector")).toContainText("says nothing about a camera");
  await screenshot(page, info, "marked");
  await rows
    .filter({ hasText: samples.camera1.flow.src })
    .dispatchEvent("mousedown", { button: 0 });
  await expect(page.locator(".inspector")).toContainText("test generator of another Mac");
});

test("a relay and a signal exclude each other on the screen", async ({ page }) => {
  await open(page, null, adapters);
  await start(page);
  const [relay] = relayStates as RelayStatus[];
  const capture = new Capture(page);
  await capture.deliver([], { relay: relay! });
  await openGenerator(page);
  await expect(main(page)).toContainText("The UDP relay is running");
  await expect(page.getByRole("button", { name: en["generator.check"] })).toBeDisabled();
  await capture.deliver([], { relay: null });
  await expect(page.getByRole("button", { name: en["generator.check"] })).toBeEnabled();
});

test("a running signal cannot be lost to Demo, and a reload does not start one", async ({ page }) => {
  await open(page, null, adapters);
  await startSignal(page);
  await expect(page.getByText("LOCAL ONLY")).toHaveCount(0);
  await expect(page.locator(".modes").getByRole("button", { name: "DEMO" })).toBeDisabled();
  await page.reload();
  await page.getByText("v0.0.0-test").waitFor();
  await openGenerator(page);
  await expect(main(page).getByLabel(en["generator.destination"])).toHaveValue("");
  await page.waitForTimeout(700);
  expect(await calls(page, "plan_generator")).toEqual([]);
  expect(await calls(page, "start_generator")).toEqual([]);
});

test("loading a profile fills in nothing here and starts nothing", async ({ page }) => {
  await open(page, null, adapters);
  const profile = {
    name: "Stage",
    nic: null,
    ipv4: null,
    target: "2.0.0.5",
    ports: [20000],
    expectedRate: null,
    cameraId: 7,
    aliases: [],
  };
  await setNative(page, { profiles: { profiles: [{ id: 1, profile }], damagedFile: null } });
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "Profiles" }).click();
  await page.getByRole("button", { name: /^Stage/ }).click();
  await page.getByRole("button", { name: /^Load/ }).click();
  await expect(page.getByLabel("UDP port", { exact: true })).toHaveValue("20000");
  await openGenerator(page);
  await expect(main(page).getByLabel(en["generator.destination"])).toHaveValue("");
  await expect(main(page).getByLabel(en["signal.PORT"])).toHaveValue("");
  for (const name of ["plan_generator", "start_generator"]) {
    expect(await commands(page, name)).toEqual([]);
  }
});
