import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { settingsInfo } from "../src/lib/contracts.samples";
import type { SettingsInfo } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// Addendum S2. What Rust reads is tested in src-tauri/src/settings.rs; here the fake
// native side answers with the samples that Rust wrote.

const [denied, granted, unknown] = settingsInfo as SettingsInfo[];
const texts = { en, ko };
const section = (page: Page, name: string) => page.getByTestId(`settings-${name}`);

async function openSettings(page: Page, language: "en" | "ko" = "en") {
  if (language === "ko") await page.locator("select.language").selectOption("ko");
  await page
    .locator(".nav")
    .getByRole("button", { name: texts[language]["nav.settings"], exact: true })
    .click();
  await expect(page.locator(".pageheading h1")).toHaveText(texts[language]["settings.title"]);
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`settings show the folders, the permission and the app (${language})`, async ({
    page,
  }, info) => {
    const text = texts[language];
    await open(page, null, undefined, "overview");
    await openSettings(page, language);
    await expect(page.getByTestId("recordings-folder")).toHaveText(denied!.recordingsFolder);
    await expect(page.getByTestId("capture-access")).toHaveText(text["settings.access.DENIED"]);
    await expect(section(page, "capture")).toContainText(text["settings.accessNote.DENIED"]);
    await expect(section(page, "capture")).toContainText(text["settings.directUdp"]);
    const about = section(page, "about");
    for (const value of [
      "0.0.0-test",
      denied!.osVersion,
      denied!.dataFolder,
      "trace.olkivlabs.io/privacy/",
      "trace.olkivlabs.io/support/",
    ]) {
      await expect(about).toContainText(value);
    }
    await expect(page.locator(".inspector")).toHaveCount(0);
    await expectNoClippedControls(page);
    await screenshot(page, info, `settings-${language}`);
  });
}

test("each permission answer has its own text, and a missing folder is explained", async ({
  page,
}) => {
  await open(page, null, undefined, "overview");
  await setNative(page, { settingsInfo: granted! });
  await openSettings(page);
  await expect(page.getByTestId("capture-access")).toHaveText("Allowed");
  await expect(section(page, "capture")).toContainText(en["settings.accessNote.GRANTED"]);
  await expect(section(page, "folders")).toContainText(en["settings.folderNotYet"]);

  await setNative(page, { settingsInfo: unknown! });
  await page.locator(".nav").getByRole("button", { name: "Overview" }).click();
  await openSettings(page);
  await expect(page.getByTestId("capture-access")).toHaveText("Unknown");
  await expect(section(page, "folders")).not.toContainText(en["settings.folderNotYet"]);
});

test("Show in Finder asks Rust and nothing else, and the screen changes nothing", async ({
  page,
}) => {
  await open(page, null, undefined, "overview");
  await openSettings(page);
  await section(page, "folders").getByRole("button", { name: "Show in Finder" }).click();
  await expect.poll(async () => (await commands(page, "reveal_folder")).length).toBe(1);
  expect((await commands(page, "reveal_folder"))[0]!.args).toEqual({});
  const called = await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));
  expect([...new Set(called)].sort()).toEqual([
    "app_info",
    "diagnose", // the overview judges the six checks; it reads only
    "list_nics",
    "reveal_folder",
    "settings_info",
    "update_settings",
  ]);
});

test("language and updates are the same settings as elsewhere", async ({ page }) => {
  await open(page, null, undefined, "overview");
  await openSettings(page);

  // The language of the screen and of the menu at the top.
  await section(page, "general").locator("select").selectOption("ko");
  await expect(page.locator("select.language")).toHaveValue("ko");
  await expect(page.locator(".pageheading h1")).toHaveText(ko["settings.title"]);
  await page.locator("select.language").selectOption("en");
  await expect(section(page, "general").locator("select")).toHaveValue("en");

  // Automatic checks: off in the fake. Turned on here, the panel shows it.
  const checkbox = section(page, "updates").getByRole("checkbox");
  await expect(checkbox).not.toBeChecked();
  await checkbox.check();
  await expect.poll(async () => (await commands(page, "save_update_settings")).length).toBe(1);
  expect((await commands(page, "save_update_settings"))[0]!.args).toEqual({
    settings: { autoCheck: true, introSeen: true },
  });
  await page.locator(".footer-version").click();
  await expect(page.getByRole("dialog").getByRole("checkbox")).toBeChecked();
  await page.keyboard.press("Escape");

  // A check by hand shows its result in both places.
  await section(page, "updates").getByRole("button", { name: en["update.checkNow"] }).click();
  await expect(page.getByTestId("settings-update-status")).toHaveText(
    en["update.current"].replace("{current}", "0.0.0-test"),
  );
  expect(await commands(page, "check_update")).toHaveLength(1);
});

test("Demo shows no folder or permission and does not ask for them", async ({ page }) => {
  await open(page, null, undefined, "overview");
  await page.locator(".modes").getByRole("button", { name: "DEMO" }).click();
  await expect(page.getByTestId("demo-badge")).toBeVisible();
  await page.getByText("v0.0.0-test").waitFor();
  await openSettings(page);
  await expect(page.locator(".notice").first()).toHaveText(en["settings.demo"]);
  await expect(page.getByTestId("recordings-folder")).toHaveText("—");
  await expect(section(page, "folders").getByRole("button")).toBeDisabled();
  expect(await commands(page, "settings_info")).toEqual([]);
});
