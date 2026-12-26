import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { diagnoses, savedDiagnosis } from "../src/lib/contracts.samples";
import type { FolderEntry, SavedDiagnosis } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// Addendum V7. The file is read in Rust (src-tauri/src/tests/recordings.rs); here the fake
// native side answers with a sample of what Rust returns.

const texts = { en, ko };
type Language = keyof typeof texts;

const saved = savedDiagnosis as SavedDiagnosis;
const DIAGNOSIS = saved.file;
const EXPORT = "Stage_2026-01-02_03-04-05.json";

const entry = (change: Partial<FolderEntry>): FolderEntry => ({
  file: EXPORT,
  kind: "JSON",
  bytes: 5_120,
  modifiedUnixMillis: Date.UTC(2026, 11, 26, 1, 15, 0),
  active: false,
  diagnosis: false,
  ...change,
});

const files = [entry({ file: DIAGNOSIS, diagnosis: true, bytes: 4_096 }), entry({})];

const row = (page: Page, file: string) => page.locator(`tr[data-file="${file}"]`);
const nav = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name, exact: true });
const results = (page: Page) =>
  page.locator("tr[data-stage]").evaluateAll((rows) =>
    rows.map((row) => (row as HTMLElement).dataset.result),
  );

async function openSessions(page: Page, language: Language) {
  await open(page);
  await setNative(page, { recordings: { folder: "/recordings", files } });
  if (language === "ko") await page.locator("select.language").selectOption("ko");
  await nav(page, texts[language]["nav.sessions"]).click();
  return texts[language];
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`a saved diagnosis is listed as one and opens as it was saved (${language})`, async ({
    page,
  }, info) => {
    const text = await openSessions(page, language);
    await setNative(page, { savedDiagnosis: saved });
    await expect(row(page, DIAGNOSIS).locator("td").nth(1)).toHaveText(text["fileKind.DIAGNOSIS"]);
    await expect(row(page, EXPORT).locator("td").nth(1)).toHaveText(text["fileKind.JSON"]);
    await expectWholeCells(page, ".recordings");

    // Another JSON file cannot be opened as a diagnosis.
    await row(page, EXPORT).click();
    const open = page.getByRole("button", { name: text["recordingInspector.openDiagnosis"] });
    await expect(open).toHaveCount(0);

    await row(page, DIAGNOSIS).click();
    await expect(page.locator(".inspector")).toContainText(text["fileKind.DIAGNOSIS.note"]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `saved-list-${language}`);
    await open.click();

    // The diagnostics screen shows the judgement of that time, not the present one.
    expect((await commands(page, "read_diagnosis")).map(({ args }) => args)).toEqual([
      { file: DIAGNOSIS },
    ]);
    const banner = page.getByTestId("viewing-saved");
    await expect(banner).toContainText(DIAGNOSIS);
    await expect(banner).toContainText(saved.appVersion);
    await expect.poll(() => results(page)).toEqual(saved.diagnosis.stages.map((s) => s.status));
    const live = diagnoses.nothing!.diagnosis.stages.map((s) => s.status);
    expect(live).not.toEqual(saved.diagnosis.stages.map((s) => s.status));
    await expect(page.getByRole("button", { name: text["diagnostics.save"] })).toHaveCount(0);
    const focus = saved.diagnosis.focus!;
    const inspector = page.locator(".inspector");
    await expect(inspector.locator("h2")).toHaveText(text[`stage.${focus}`]);
    await expect(row(page, "x").or(page.locator(`tr[data-stage="${focus}"]`))).toHaveClass(
      /selected/,
    );
    const statements = page.getByTestId("saved-statements");
    await expect(statements).toContainText(saved.observations.adapter?.name ?? text["savedDiagnosis.none"]);
    await expect(statements).toContainText(text["savedDiagnosis.notAnswered"]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `saved-open-${language}`);

    // Back to the present: the live answer returns, and saving is possible again.
    await page.getByRole("button", { name: text["savedDiagnosis.close"] }).click();
    await expect(banner).toHaveCount(0);
    await expect.poll(() => results(page)).toEqual(live);
    await expect(page.getByRole("button", { name: text["diagnostics.save"] })).toBeVisible();
  });
}

test("a file that cannot be read stays closed and says why", async ({ page }, info) => {
  const text = await openSessions(page, "en");
  await setNative(page, { savedDiagnosis: { code: "DIAGNOSIS_DAMAGED" } });
  await row(page, DIAGNOSIS).click();
  await page.getByRole("button", { name: text["recordingInspector.openDiagnosis"] }).click();
  await expect(page.locator(".inspector").getByRole("alert")).toHaveText(
    text["error.DIAGNOSIS_DAMAGED"],
  );
  await expect(page.locator(".pageheading h1")).toHaveText(text["sessions.title"]);
  await screenshot(page, info, "saved-damaged");

  await setNative(page, { savedDiagnosis: { code: "UNSUPPORTED_DIAGNOSIS", found: 3 } });
  await page.getByRole("button", { name: text["recordingInspector.openDiagnosis"] }).click();
  await expect(page.locator(".inspector").getByRole("alert")).toHaveText(
    text["error.UNSUPPORTED_DIAGNOSIS"].replace("{found}", "3"),
  );
  await expect(page.getByTestId("viewing-saved")).toHaveCount(0);
});
