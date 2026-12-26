import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { comparisonReports, snapshotErrors, snapshotList } from "../src/lib/contracts.samples";
import type { ComparisonReport, SnapshotError } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// The settings here are invented, and the native side is a fake. The comparisons were
// made by the rules in Rust.

const texts = { en, ko };
const reports = comparisonReports as ComparisonReport[];
const [changed, , unknown] = reports;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const result = (page: Page) => page.getByTestId("comparison");

async function openSnapshots(page: Page, language: keyof typeof texts = "en") {
  if (language === "ko") await page.locator('select:has(option[value="ko"])').selectOption("ko");
  const text = texts[language];
  await button(page, text["nav.network"]).click();
  await page.getByRole("tab", { name: text["snapshots.title"] }).click();
  return text;
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`a snapshot is taken and compared with this Mac (${language})`, async ({ page }, info) => {
    await open(page);
    await setNative(page, { comparison: changed! });
    const text = await openSnapshots(page, language);
    const panel = page.locator(".snapshots");
    await expect(panel).toContainText(text["snapshots.none"]);
    await expect(button(page, text["snapshots.take"])).toBeDisabled();
    for (const name of ["Before rigging", "After rigging"]) {
      await page.getByRole("textbox", { name: text["snapshots.name"] }).fill(name);
      await button(page, text["snapshots.take"]).click();
      await expect(panel.locator("[data-snapshot]").first()).toContainText(name);
    }
    await expectNoClippedControls(page);
    await screenshot(page, info, `snapshots-${language}`);

    await page.locator(".compare select").first().selectOption("1");
    await button(page, text["snapshots.compare"]).click();
    expect((await commands(page, "compare_snapshots")).map(({ args }) => args)).toEqual([
      { before: 1, after: null },
    ]);
    const kinds = { ADDED: 1, REMOVED: 2, CHANGED: 4, UNKNOWN: 2, SAME: 1 } as const;
    const counts = Object.entries(kinds).map(
      ([kind, value]) => `${text[`difference.${kind as keyof typeof kinds}`]} ${value}`,
    );
    await expect(page.getByTestId("comparison-counts")).toHaveText(counts.join(" · "));

    // The renamed adapter is one adapter, and the match by name only says so.
    const item = (name: string) => result(page).locator(`[data-item="${name}"]`);
    await expect(item("en8")).toContainText(text["matched.HARDWARE"]);
    const cells = (name: string, index: number) =>
      item(name).locator("[data-kind]").nth(index).locator("td");
    const renamed = [text["snapshotField.INTERFACE"], text["difference.CHANGED"], "en7", "en8"];
    await expect(cells("en8", 0)).toHaveText(renamed);
    await expect(item("utun4")).toContainText(text["matched.NAME"]);
    await expect(item("utun5")).toContainText(text["matched.NONE"]);
    const dns = [text["snapshots.dns"], text["difference.CHANGED"], "10.1.0.53", "172.16.0.1"];
    await expect(cells("dns", 0)).toHaveText(dns);
    // Unknown is written out, and never shown as none.
    const link = item("utun4").locator('[data-kind="UNKNOWN"] td');
    await expect(link).toHaveText([
      text["snapshotField.LINK"],
      text["difference.UNKNOWN"],
      text.unknown,
      text.unknown,
    ]);
    await expect(result(page).locator('[data-kind="SAME"]')).toHaveCount(0);
    await expectWholeCells(page, '[data-testid="comparison"]');
    await result(page).scrollIntoViewIfNeeded();
    await result(page).evaluate((element) => element.scrollIntoView());
    await screenshot(page, info, `comparison-${language}`);
    await item("routes").evaluate((element) => element.scrollIntoView({ block: "end" }));
    await screenshot(page, info, `comparison-routes-${language}`);

    await result(page).getByLabel(text["snapshots.showSame"]).check();
    await expect(result(page).locator('[data-kind="SAME"]').first()).toBeAttached();
    await button(page, text["snapshots.save"]).click();
    const [saved] = await commands(page, "save_comparison");
    expect(saved!.args.id).toBe(changed!.id);
    await expect(panel.getByRole("status")).toContainText(`${saved!.args.name as string}.json`);
  });
}

test("a missing route table is not an empty one", async ({ page }) => {
  await open(page);
  await setNative(page, { snapshots: snapshotList, comparison: unknown! });
  await openSnapshots(page);
  await button(page, "Compare").click();
  await expect(result(page)).toContainText(en["snapshots.routesUnknown"]);
  await expect(result(page).locator('[data-item="routes"]')).toHaveCount(0);
  await expect(result(page).locator('[data-item="dns"]')).toContainText("Unknown");
});

test("an equal comparison says so", async ({ page }) => {
  await open(page);
  const same = structuredClone(changed!);
  Object.assign(same.comparison, { adapters: [], routes: [] });
  Object.assign(same.comparison.dns, { kind: "SAME", after: same.comparison.dns.before });
  await setNative(page, { snapshots: snapshotList, comparison: same });
  await openSnapshots(page);
  await button(page, "Compare").click();
  await expect(result(page)).toContainText(en["snapshots.noDifference"]);
});

test("a damaged file is named, and deleting needs a second click", async ({ page }, info) => {
  await open(page);
  await setNative(page, { snapshots: snapshotList });
  await openSnapshots(page);
  const panel = page.locator(".snapshots");
  await expect(panel).toContainText("/snapshots.damaged-1.json");
  await button(page, "Delete Before rigging").click();
  expect(await commands(page, "delete_snapshot")).toEqual([]);
  await expectNoClippedControls(page);
  await screenshot(page, info, "snapshots-damaged");
  await button(page, "Keep").click();
  await button(page, "Delete Before rigging").click();
  await button(page, "Delete for good").click();
  await expect(panel.locator("[data-snapshot]")).toHaveCount(1);
  expect((await commands(page, "delete_snapshot")).map(({ args }) => args)).toEqual([{ id: 1 }]);
});

test("at the limit nothing is deleted for a new snapshot", async ({ page }) => {
  await open(page);
  await setNative(page, { snapshots: { ...snapshotList, limit: 2, damagedFile: null } });
  await openSnapshots(page);
  await page.getByRole("textbox", { name: "Name" }).fill("One more");
  await expect(button(page, "Take snapshot")).toBeDisabled();
  await expect(page.locator(".snapshots")).toContainText("2 snapshots are saved");
});

test("a refusal is shown, and the panel offers no way to apply a snapshot", async ({ page }) => {
  await open(page);
  const refusal = (snapshotErrors as SnapshotError[]).find(({ code }) => code === "STORAGE_FULL")!;
  await setNative(page, { snapshots: snapshotList, snapshotError: refusal });
  await openSnapshots(page);
  await page.getByRole("textbox", { name: "Name" }).fill("One more");
  await button(page, "Take snapshot").click();
  await expect(page.locator(".snapshots").getByRole("alert")).toHaveText("The disk is full.");
  await setNative(page, { comparison: changed!, snapshotError: null });
  await button(page, "Compare").click();
  await expect(result(page)).toBeVisible();
  const labels = await page.locator(".snapshots button").allInnerTexts();
  expect([...new Set(labels)].sort()).toEqual(["Compare", "Delete", "Save as JSON", "Take snapshot"]);
  const called = await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));
  const known = [
    "app_info",
    "compare_snapshots",
    "diagnose", // the overview judges the six checks at the start; it reads only
    "list_nics",
    "list_snapshots",
    "take_snapshot",
    "update_settings",
  ];
  expect([...new Set(called)].sort()).toEqual(known);
});
