import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { savedDiagnosis, savedDiagnosisVersion1 } from "../src/lib/contracts.samples";
import type { EventLog, FolderEntry, SavedDiagnosis } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

// Addendum V8. The detection is tested with the real stores in src/lib/events.test.ts;
// here the log is seen through the fake native side, which sends nothing.

const texts = { en, ko };
type Language = keyof typeof texts;

const nav = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name, exact: true });
const tab = (page: Page, name: RegExp | string) => page.getByRole("tab", { name });
const filter = (page: Page, name: string | RegExp) =>
  page.locator(".event-filters").getByRole("button", { name });
const codes = (page: Page) =>
  page.locator("tr[data-code]").evaluateAll((rows) =>
    rows.map((row) => (row as HTMLElement).dataset.code),
  );

async function openEvents(page: Page, text: typeof en) {
  await nav(page, text["nav.diagnostics"]).click();
  await tab(page, new RegExp(`^${text["events.title"]}`)).click();
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const satisfies Language[]) {
  test(`a capture and an adapter loss are logged, filtered and cleared (${language})`, async ({
    page,
  }, info) => {
    const text = texts[language];
    await open(page);
    await start(page, { interface: "en7" });
    const capture = new Capture(page);
    await capture.deliver([samples.valid], { advanceMs: 1_000, streams: { valid: {} } });
    await capture.deliver([samples.badChecksum], {
      advanceMs: 1_000,
      streams: { valid: { checksumErrors: 1 } },
    });
    // The adapter loses its link: the next read of the adapters shows it.
    await setNative(page, { adapters: [adapter({ link: "DOWN" })] });
    if (language === "ko") await page.locator("select.language").selectOption("ko");
    await openEvents(page, text);

    // Newest first, each change once.
    await expect
      .poll(() => codes(page), { timeout: 6_000 })
      .toEqual(["ADAPTER_LOST", "D1_ERRORS", "VALID_D1", "UDP_FIRST", "CAPTURE_STARTED"]);
    await expect(page.locator('tr[data-code="ADAPTER_LOST"]')).toContainText("en7");
    await expect(tab(page, new RegExp(`${text["events.title"]} 5$`))).toBeVisible();
    await expectNoClippedControls(page);
    await screenshot(page, info, `events-live-${language}`);

    // Only the chosen kinds.
    await filter(page, `${text["eventKind.RECEPTION"]} 3`).click();
    await expect.poll(() => codes(page)).toEqual(["ADAPTER_LOST", "D1_ERRORS"]);
    await filter(page, `${text["eventKind.CONNECTION"]} 1`).click();
    await filter(page, `${text["eventKind.ERROR"]} 1`).click();
    await expect(page.locator(".event-list .empty")).toHaveText(text["events.filteredOut"]);
    for (const kind of ["RECEPTION", "CONNECTION", "ERROR"] as const) {
      await filter(page, new RegExp(`^${text[`eventKind.${kind}`]} `)).click();
    }
    await expect.poll(() => codes(page)).toHaveLength(5);

    // Saving puts the log into the file, as the UI holds it.
    await page.getByRole("button", { name: text["diagnostics.save"] }).click();
    await expect.poll(async () => (await commands(page, "save_diagnosis")).length).toBe(1);
    const [save] = await commands(page, "save_diagnosis");
    const events = save!.args.events as EventLog;
    expect(events.dropped).toBe(0);
    expect(events.entries.map(({ event }) => event.code)).toEqual([
      "CAPTURE_STARTED",
      "UDP_FIRST",
      "VALID_D1",
      "D1_ERRORS",
      "ADAPTER_LOST",
    ]);
    expect(events.entries[0]!.event).toEqual({
      code: "CAPTURE_STARTED",
      provider: "DIRECT_UDP",
      interface: "en7",
    });

    await page.getByRole("button", { name: text["events.clear"] }).click();
    await expect(page.locator(".event-list .empty")).toHaveText(text["events.none"]);
    await expect(tab(page, new RegExp(`${text["events.title"]} 0$`))).toBeVisible();
  });
}

const savedFiles: FolderEntry[] = [
  {
    file: savedDiagnosis.file,
    kind: "JSON",
    bytes: 9_000,
    modifiedUnixMillis: Date.UTC(2026, 11, 26, 1, 15),
    active: false,
    diagnosis: true,
  },
];

async function openSaved(page: Page, saved: SavedDiagnosis) {
  await open(page);
  await setNative(page, { recordings: { folder: "/recordings", files: savedFiles }, savedDiagnosis: saved });
  await nav(page, "Sessions").click();
  await page.locator(`tr[data-file="${savedFiles[0]!.file}"]`).click();
  await page.getByRole("button", { name: "Open diagnosis" }).click();
  await tab(page, /^Event log/).click();
}

test("the log of a saved diagnosis is shown as saved, with its dropped count", async ({
  page,
}, info) => {
  const saved = savedDiagnosis as SavedDiagnosis;
  await openSaved(page, saved);
  const expected = saved.events!.entries.map(({ event }) => event.code).reverse();
  await expect.poll(() => codes(page)).toEqual(expected);
  await expect(page.getByTestId("events-dropped")).toHaveText(
    en["events.dropped"].replace("{count}", "3"),
  );
  // A saved log cannot be cleared.
  await expect(page.getByRole("button", { name: en["events.clear"] })).toHaveCount(0);
  await expect(page.locator('tr[data-code="TCP_PORT"]').first()).toContainText("192.0.2.5:25");
  await expectNoClippedControls(page);
  await screenshot(page, info, "events-saved");
});

test("a file of version 1 says that it has no event log", async ({ page }) => {
  await openSaved(page, savedDiagnosisVersion1 as SavedDiagnosis);
  await expect(page.getByTestId("events-missing")).toHaveText(en["events.notSaved"]);
  await expect(tab(page, /^Event log 0$/)).toBeVisible();
});
