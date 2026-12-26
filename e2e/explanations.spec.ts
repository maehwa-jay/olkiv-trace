import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { open } from "./native";

// Addendum V9: every screen says in one line what it is for. The native side is a fake.

const texts = { en, ko };
type Language = keyof typeof texts;
type Key = keyof typeof en;

const views: [Key, Key][] = [
  ["nav.capture", "page.description"],
  ["nav.diagnostics", "diagnostics.description"],
  ["nav.generator", "generator.description"],
  ["nav.sessions", "sessions.description"],
];

// The same as `networkTabs` in src/lib/network.ts, which cannot be imported here.
const networkTabs = [
  "discovery",
  "reach",
  "routes",
  "snapshots",
  "change",
  "secondary",
  "relay",
  "profiles",
] as const;

/** Lines that a text takes on the screen. */
const lines = (page: Page) =>
  page.locator(".pageheading .description").evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    return new Set([...range.getClientRects()].map((box) => Math.round(box.top))).size;
  });

const nav = (page: Page, name: string) =>
  page.locator(".nav").getByRole("button", { name, exact: true });

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const satisfies Language[]) {
  test(`every screen explains itself in one line (${language})`, async ({ page }, info) => {
    const text = texts[language];
    await open(page);
    if (language === "ko") await page.locator("select.language").selectOption("ko");

    for (const [view, description] of views) {
      await nav(page, text[view]).click();
      const shown = page.locator(".pageheading .description");
      await expect(shown).toHaveText(text[description]);
      expect(text[description].trim().length).toBeGreaterThan(20);
      expect(await lines(page), view).toBe(1);
    }

    // On the network screen, each tab explains itself.
    await nav(page, text["nav.network"]).click();
    for (const tab of networkTabs) {
      await page.getByRole("tab", { name: text[`${tab}.title` as Key] }).click();
      // In the heading, in place of a general description, and on one line.
      const note = page.locator(".pageheading .description");
      await expect(note).toHaveText(text[`${tab}.explain` as Key]);
      expect(await lines(page), tab).toBe(1);
    }
    await page.getByRole("tab", { name: text["reach.title"] }).click();
    await expectNoClippedControls(page);
    await screenshot(page, info, `explanation-network-${language}`);

    await nav(page, text["nav.capture"]).click();
    await expectNoClippedControls(page);
    await screenshot(page, info, `explanation-capture-${language}`);
  });
}

test("the Free-D capture is explained as camera tracking for XR", () => {
  expect(en["page.description"]).toMatch(/camera/i);
  expect(en["page.description"]).toMatch(/XR/);
  expect(ko["page.description"]).toMatch(/카메라/);
  expect(ko["page.description"]).toMatch(/XR/);
  expect(en["reach.explain"]).toMatch(/SSH/);
});
