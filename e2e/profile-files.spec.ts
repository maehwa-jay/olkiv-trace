import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { importCandidates, profileList } from "../src/lib/contracts.samples";
import type { ImportCandidate, Profile } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// Files here are invented, and the native side is a fake. The rules for a file are tested
// in Rust: `crates/trace-core/tests/profiles.rs` and `src-tauri/src/tests/profiles.rs`.

const texts = { en, ko };
type Language = keyof typeof texts;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const pick = (page: Page, content: string, name = "site-a.json") =>
  page
    .getByTestId("profile-file")
    .setInputFiles({ name, mimeType: "application/json", buffer: Buffer.from(content) });

async function openProfiles(page: Page, language: Language = "en") {
  await open(page);
  await setNative(page, { profiles: { ...profileList, damagedFile: null } });
  if (language === "ko") await page.locator('select:has(option[value="ko"])').selectOption("ko");
  const text = texts[language];
  await button(page, text["nav.network"]).click();
  await page.getByRole("tab", { name: text["profiles.title"] }).click();
  await expect(page.locator(".profile-list .device")).toHaveCount(3);
  return text;
}

const commandsThatWrite = async (page: Page) =>
  (await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command))).filter(
    (command) => !/^(app_info|list_|preview_|update_settings$|diagnose$)/.test(command),
  );

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`a file is shown before it is added (${language})`, async ({ page }, info) => {
    const text = await openProfiles(page, language);
    await setNative(page, { importPreview: importCandidates });
    await expectNoClippedControls(page);

    // The button opens the file panel of macOS, or here of the browser.
    const chooser = page.waitForEvent("filechooser");
    await button(page, text["profileFiles.import"]).click();
    expect((await chooser).isMultiple()).toBe(false);

    const document = '{ "site": "로봇암" }\n';
    await pick(page, document);
    // Otherwise choosing the same file again, once corrected, would do nothing.
    await expect(page.getByTestId("profile-file")).toHaveValue("");
    const panel = page.getByRole("region", { name: text["profileFiles.importTitle"] });
    await expect(panel).toContainText("site-a.json");
    await expect(page.getByTestId("import-summary")).toContainText("3");
    const rows = panel.locator("tbody tr");
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText("2.0.0.10/24");
    await expect(rows.nth(0)).toContainText(text["profileFiles.nameSaved"]);
    await expect(rows.nth(1)).toContainText(text["profileFiles.nameRepeated"]);
    await expect(rows.nth(2).locator("td").last()).toHaveText("");
    await expectNoClippedControls(page);
    await screenshot(page, info, `profile-import-${language}`);
    expect(await commandsThatWrite(page)).toEqual([]);

    // Cancelled: nothing was saved, and the same file can be chosen again.
    await button(page, text["profileFiles.cancel"]).click();
    await expect(panel).toHaveCount(0);
    await expect(page.locator(".profile-list .device")).toHaveCount(3);
    expect(await commandsThatWrite(page)).toEqual([]);

    await pick(page, document);
    await button(page, text["profileFiles.add"].replace("{count}", "3")).click();
    await expect(page.getByRole("status").filter({ hasText: "3" })).toBeVisible();
    await expect(page.locator(".profile-list .device")).toHaveCount(6);
    expect((await commands(page, "import_profiles")).map(({ args }) => args)).toEqual([{ document }]);
    expect(await commandsThatWrite(page)).toEqual(["import_profiles"]);
    await screenshot(page, info, `profile-imported-${language}`);
  });

  test(`a refused file is explained (${language})`, async ({ page }, info) => {
    const text = await openProfiles(page, language);
    const reason = { code: "INVALID_PORT", port: 70_000 } as const;
    await setNative(page, {
      importPreview: {
        code: "IMPORT_REJECTED",
        reason: { code: "INVALID_PROFILE", index: 1, reason },
      },
    });
    await pick(page, "{}");
    const alert = page.getByRole("alert");
    await expect(alert).toContainText(text["profileFiles.failed.import"].replace(" {reason}", ""));
    await expect(alert).toContainText("70000");
    await expect(button(page, text["profileFiles.add"].replace("{count}", "0"))).toBeDisabled();
    await expectNoClippedControls(page);
    await screenshot(page, info, `profile-import-refused-${language}`);

    await pick(page, " ".repeat(4 * 1024 * 1024 + 1));
    await expect(alert).toContainText(text["profileError.import.TOO_LARGE"]);
    expect(await commands(page, "preview_profile_import")).toHaveLength(1);
    expect(await commandsThatWrite(page)).toEqual([]);
    await expect(page.locator(".profile-list .device")).toHaveCount(3);
  });

  test(`an export names its content and its place (${language})`, async ({ page }, info) => {
    const text = await openProfiles(page, language);
    await button(page, text["profileFiles.export"]).click();
    const panel = page.getByRole("region", { name: text["profileFiles.exportTitle"] });
    await expect(panel).toContainText(text["profileFiles.privacy"]);
    const boxes = panel.getByRole("checkbox");
    await expect(boxes).toHaveCount(3);
    for (const box of await boxes.all()) await expect(box).toBeChecked();
    await expectNoClippedControls(page);
    await screenshot(page, info, `profile-export-${language}`);
    for (const box of await boxes.all()) await box.uncheck();
    const write = (count: number) =>
      button(page, text["profileFiles.write"].replace("{count}", String(count)));
    await expect(write(0)).toBeDisabled();
    await boxes.nth(2).check();
    await boxes.nth(0).check();
    expect(await commandsThatWrite(page)).toEqual([]);

    await setNative(page, { exportError: { code: "STORAGE_FULL" } });
    await write(2).click();
    await expect(page.getByRole("alert")).toContainText(text["storageError.STORAGE_FULL"]);
    await setNative(page, { exportError: null });
    await write(2).click();
    const done = page.getByRole("status").filter({ hasText: "/recordings/profiles_" });
    await expect(done).toContainText(text["profileFiles.privacy"]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `profile-exported-${language}`);
    const [, call] = await commands(page, "export_profiles");
    expect(call!.args.ids).toEqual([1, 3]);
    await done.getByRole("button").click();
    const file = `${call!.args.name as string}.json`;
    expect((await commands(page, "reveal_recording")).map(({ args }) => args)).toEqual([{ file }]);
  });
}

test("unsaved changes are kept, and block both buttons", async ({ page }) => {
  await openProfiles(page);
  const name = page.getByRole("form").getByLabel("Name", { exact: true });
  await name.fill("New");
  await expect(button(page, "Import…")).toBeDisabled();
  await expect(button(page, "Export…")).toBeDisabled();
  await button(page, "Revert").click();
  await button(page, "Export…").click();
  // A profile in the list leads back to the editor.
  await page.locator(".profile-list .device").first().click();
  await expect(name).toHaveValue("Stage");
});

test("a long file is shown whole, and its buttons stay in view", async ({ page }, info) => {
  await openProfiles(page);
  const profile: Profile = {
    ...importCandidates[0]!.profile,
    name: "W".repeat(64),
    ports: Array.from({ length: 64 }, (_, index) => 65_535 - index),
  };
  const importPreview: ImportCandidate[] = Array.from({ length: 40 }, () => ({
    profile,
    nameSaved: true,
    nameRepeated: true,
  }));
  await setNative(page, { importPreview });
  await pick(page, "{}");
  await expect(page.locator(".import-list tbody tr")).toHaveCount(40);
  const cut = await page
    .locator(".import-list td")
    .evaluateAll((cells) => cells.filter((cell) => cell.scrollWidth > cell.clientWidth).length);
  expect(cut).toBe(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "profile-import-long");
  await button(page, "Add profiles (40)").click();
  await expect(page.locator(".profile-list .device")).toHaveCount(43);
});
