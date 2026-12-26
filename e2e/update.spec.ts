import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { updateChecks, updateErrors } from "../src/lib/contracts.samples";
import type { UpdateCheck, UpdateError, UpdateSettings } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { englishLeft, expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// v0.4 automatic updates (U1, U2, U5). Rust checks the signature and replaces the bundle
// (src-tauri/src/update.rs, scripts/update-check.py); here the fake native side answers
// with samples of what Rust returns.

const texts = { en, ko };
type Language = keyof typeof texts;

const [, available] = updateChecks as UpdateCheck[];
const errors = updateErrors as UpdateError[];
const error = (code: UpdateError["code"]) => errors.find((each) => each.code === code)!;
const busy = (activity: string) =>
  errors.find((each) => each.code === "BUSY" && each.activity === activity)!;

const FIRST_CHECK_MS = 5_000;
const DAY_MS = 24 * 60 * 60 * 1000;

const toast = (page: Page) => page.locator(".update-toast");
const panel = (page: Page) => page.getByRole("dialog");
const version = (page: Page) => page.locator(".footer-version");

async function start(
  page: Page,
  language: Language,
  options: { settings?: UpdateSettings; check?: UpdateCheck | UpdateError } = {},
) {
  await page.clock.install();
  await page.addInitScript((settings) => {
    window.initialUpdateSettings = settings;
  }, options.settings ?? { autoCheck: true, introSeen: true });
  await open(page);
  if (options.check) await setNative(page, { updateCheck: options.check });
  if (language === "ko") await page.locator("select.language").selectOption("ko");
  return texts[language];
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`the first start says that the app checks, and can turn it off (${language})`, async ({
    page,
  }, info) => {
    const text = await start(page, language, {
      settings: { autoCheck: true, introSeen: false },
    });
    await expect(toast(page)).toContainText(text["update.introTitle"]);
    await expect(toast(page)).toContainText("trace.olkivlabs.io");
    await expectNoClippedControls(page);
    if (language === "ko") expect(await englishLeft(page)).toEqual([]);
    await screenshot(page, info, `update-intro-${language}`);

    await toast(page).getByRole("button", { name: text["update.introOff"] }).click();
    await expect(toast(page)).toHaveCount(0);
    const [saved] = await commands(page, "save_update_settings");
    expect(saved!.args.settings).toEqual({ autoCheck: false, introSeen: true });

    // Off means no request, also a day later.
    await page.clock.runFor(FIRST_CHECK_MS);
    await page.clock.fastForward(DAY_MS);
    expect(await commands(page, "check_update")).toHaveLength(0);
  });

  test(`a new version is offered, downloaded and installed only on request (${language})`, async ({
    page,
  }, info) => {
    const text = await start(page, language, { check: available });
    expect(await commands(page, "check_update")).toHaveLength(0);
    await page.clock.runFor(FIRST_CHECK_MS);
    await expect(toast(page)).toContainText(
      text["update.available"].replace("{version}", "0.4.1"),
    );
    await expect(toast(page).locator(".notes li")).toHaveText(["Fixes"]);
    await expect(page.getByTestId("update-ready")).toBeVisible();
    // Nothing is downloaded before the user asks.
    expect(await commands(page, "install_update")).toHaveLength(0);
    await expectNoClippedControls(page);
    if (language === "ko") expect(await englishLeft(page)).toEqual([]);
    await screenshot(page, info, `update-available-${language}`);

    // Later hides it until the user opens it again.
    await toast(page).getByRole("button", { name: text["update.later"] }).click();
    await expect(toast(page)).toHaveCount(0);
    await version(page).click();
    await panel(page).getByRole("button", { name: text["update.show"] }).click();
    await expect(toast(page)).toBeVisible();

    await toast(page).getByRole("button", { name: text["update.install"] }).click();
    await expect(toast(page)).toContainText(text["update.downloadingTitle"]);
    await page.evaluate(() => window.fakeNative.progress({ received: 512, total: 1024 }));
    await expect(toast(page)).toContainText("50 %");
    await expect(toast(page).locator("progress")).toHaveAttribute("value", "50");
    await screenshot(page, info, `update-downloading-${language}`);
    expect(await commands(page, "restart_app")).toHaveLength(0);
  });

  test(`installing waits for running work, and the restart is the user's (${language})`, async ({
    page,
  }) => {
    const text = await start(page, language, { check: available });
    await setNative(page, { install: busy("CAPTURE") });
    await page.clock.runFor(FIRST_CHECK_MS);
    await toast(page).getByRole("button", { name: text["update.install"] }).click();
    await expect(toast(page)).toContainText(
      text["update.error.BUSY"].replace("{activity}", text["update.activity.CAPTURE"]),
    );
    // Still offered, so it can be installed after the capture.
    await expect(toast(page).getByRole("button", { name: text["update.install"] })).toBeEnabled();

    await setNative(page, { install: "0.4.1", restartError: busy("SIGNAL") });
    await toast(page).getByRole("button", { name: text["update.install"] }).click();
    await expect(toast(page)).toContainText(
      text["update.installed"].replace("{version}", "0.4.1"),
    );
    expect(await commands(page, "restart_app")).toHaveLength(0);
    await toast(page).getByRole("button", { name: text["update.restart"] }).click();
    await expect(toast(page)).toContainText(
      text["update.error.BUSY"].replace("{activity}", text["update.activity.SIGNAL"]),
    );
    await setNative(page, { restartError: null });
    await toast(page).getByRole("button", { name: text["update.restart"] }).click();
    await expect.poll(async () => (await commands(page, "restart_app")).length).toBe(2);
  });
}

test("a failed automatic check stays quiet, a check by hand says why", async ({ page }) => {
  const text = await start(page, "en", { check: error("OFFLINE") });
  await page.clock.runFor(FIRST_CHECK_MS);
  await expect.poll(async () => (await commands(page, "check_update")).length).toBe(1);
  await expect(toast(page)).toHaveCount(0);
  await expect(page.locator(".update-panel")).toHaveCount(0);

  await version(page).click();
  await expect(page.getByTestId("update-status")).toHaveText(text["update.notChecked"]);
  await panel(page).getByRole("button", { name: text["update.checkNow"] }).click();
  await expect(panel(page)).toContainText(text["update.error.OFFLINE"]);

  await setNative(page, { updateCheck: { state: "CURRENT", current: "0.0.0-test" } });
  await panel(page).getByRole("button", { name: text["update.checkNow"] }).click();
  await expect(page.getByTestId("update-status")).toHaveText(
    text["update.current"].replace("{current}", "0.0.0-test"),
  );
  await expect(panel(page)).not.toContainText(text["update.error.OFFLINE"]);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
});

test("checks repeat once a day while on, and stop when turned off", async ({ page }) => {
  const text = await start(page, "en");
  await page.clock.runFor(FIRST_CHECK_MS);
  await expect.poll(async () => (await commands(page, "check_update")).length).toBe(1);
  // Jumps: the poll of the adapters every 2 s would take too long to run through.
  await page.clock.fastForward(DAY_MS);
  await expect.poll(async () => (await commands(page, "check_update")).length).toBe(2);

  await version(page).click();
  await panel(page).getByLabel(text["update.auto"]).uncheck();
  const saves = await commands(page, "save_update_settings");
  expect(saves.at(-1)!.args.settings).toEqual({ autoCheck: false, introSeen: true });
  await page.clock.fastForward(DAY_MS);
  await page.clock.fastForward(DAY_MS);
  expect(await commands(page, "check_update")).toHaveLength(2);
});

test("a download that is not ours is refused and the offer stays", async ({ page }) => {
  const text = await start(page, "en", { check: available });
  await setNative(page, { install: error("BAD_SIGNATURE") });
  await page.clock.runFor(FIRST_CHECK_MS);
  await toast(page).getByRole("button", { name: text["update.install"] }).click();
  await expect(toast(page)).toContainText(text["update.error.BAD_SIGNATURE"]);
  await expect(toast(page)).toContainText(text["update.available"].replace("{version}", "0.4.1"));
});
