import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { neighbors, routeAnswers, routes } from "../src/lib/contracts.samples";
import type { RouteAnswer } from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { adapter, commands, open, setNative } from "./native";

// The tables here are invented, and the native side is a fake. The parsers are tested in
// Rust, and `scripts/compare-routes.py` compares them with the tools of macOS.

const texts = { en, ko };
type Language = keyof typeof texts;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const answer = (page: Page) => page.getByTestId("lookup-answer");
const [viaRouter, onLink, ownAddress, blocked, noRoute] = routeAnswers as RouteAnswer[];

async function openRoutes(page: Page, language: Language = "en") {
  await open(page, null, [
    adapter(),
    adapter({ bsdName: "en0", hardwareName: "Wi-Fi", kind: "WIFI", fingerprint: "wifi/x" }),
  ]);
  await setNative(page, { routes, neighbors });
  if (language === "ko") await page.locator('select:has(option[value="ko"])').selectOption("ko");
  const text = texts[language];
  await button(page, text["nav.network"]).click();
  await page.getByRole("tab", { name: text["routes.title"] }).click();
  return text;
}

async function ask(page: Page, address: string, route: RouteAnswer, text = en) {
  await setNative(page, { route });
  await page.getByLabel(text["lookup.target"]).fill(address);
  await button(page, text["lookup.ask"]).click();
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`routes, ARP and the way to an address are shown (${language})`, async ({ page }, info) => {
    const text = await openRoutes(page, language);
    const table = page.getByRole("region", { name: text["routes.table"] });
    const row = (index: number) => table.locator("tbody tr").nth(index).locator("td");
    const direct = text["nextHop.DIRECT"];
    await expect(table.locator("tbody tr")).toHaveCount(7);
    const all = text["routeUse.ALL"];
    const router = [text["routes.default"], "10.1.0.1", "en0 · Wi-Fi", all];
    await expect(row(0)).toHaveText(router);
    // A second default route that ordinary traffic does not take.
    const tunnel = [text["routes.default"], direct, "utun4", text["routeUse.SCOPED"]];
    await expect(row(1)).toHaveText(tunnel);
    await expect(row(2)).toHaveText(["2.0.0.0/24", direct, "en7 · USB LAN", all]);
    await expect(row(4)).toContainText([/192/, text["nextHop.notIpv4"], /en0/, all]);
    await expect(row(5)).toContainText([/198/, text["nextHop.BLOCKED"], /lo0/, all]);
    const unknown = text.unknown;
    await expect(row(6)).toHaveText([`203.0.113.0/${unknown}`, direct, unknown, all]);

    await ask(page, "192.0.2.1", viaRouter!, text);
    const way = ["en0 · Wi-Fi", "10.1.0.1", "10.1.2.3", text["routes.default"]];
    await expect(answer(page).locator("dd")).toHaveText(way);
    await expect(page.getByTestId("routes-read")).toHaveText(/\d\d:\d\d:\d\d/);
    await expectNoClippedControls(page);
    await expectWholeCells(page, ".routes");
    await screenshot(page, info, `routes-${language}`);

    const cache = page.getByRole("region", { name: text["neighbors.title"] });
    await cache.scrollIntoViewIfNeeded();
    const states = ["LEARNED", "EXPIRED", "PERMANENT", "INCOMPLETE", "UNKNOWN"] as const;
    for (const [index, state] of states.entries()) {
      const cells = cache.locator(`[data-neighbor="2.0.0.${index + 5}"] td`);
      await expect(cells.last()).toHaveText(text[`neighborState.${state}`]);
      await expect(cells.nth(1)).toHaveText(index < 3 ? "02:00:00:00:00:05" : unknown);
    }
    const everyone = cache.locator('[data-neighbor="2.0.0.255"]');
    await expect(everyone).toContainText(text["neighbors.group"]);
    await expect(page.locator(".routes")).toContainText(text["neighbors.note"]);
    await page.getByText(text["neighbors.note"]).scrollIntoViewIfNeeded();
    await screenshot(page, info, `arp-${language}`);
  });
}

test("no state of the cache calls a device offline", () => {
  for (const text of [en, ko]) {
    for (const [key, message] of Object.entries(text)) {
      if (/^neighborState/.test(key)) expect(message).not.toMatch(/\boff|dead|unreachable|꺼|오프라인|연결 끊김/i);
    }
  }
});

test("only reading commands are called, and nothing is asked before a question", async ({ page }) => {
  await openRoutes(page);
  await expect(page.locator("[data-route]")).toHaveCount(7);
  expect(await commands(page, "lookup_route")).toEqual([]);
  await expect(button(page, "Find route")).toBeDisabled();
  await ask(page, "2.0.0.5", onLink!);
  await expect(answer(page)).toContainText("Direct, no gateway");
  await setNative(page, { routes: routes.slice(0, 1) });
  await button(page, "Read again").click();
  await expect(page.locator("[data-route]")).toHaveCount(1);
  const called = await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));
  expect([...new Set(called)].sort()).toEqual([
    "app_info",
    "diagnose", // the overview judges the six checks at the start; it reads only
    "list_nics",
    "lookup_route",
    "read_neighbors",
    "read_routes",
    "update_settings",
  ]);
  expect((await commands(page, "lookup_route")).map(({ args }) => args)).toEqual([
    { target: "2.0.0.5" },
  ]);
});

test("each kind of answer is told apart, and an edit takes it away", async ({ page }) => {
  await openRoutes(page);
  await ask(page, "2.0.0.10", ownAddress!);
  await expect(answer(page)).toContainText("an address of this Mac");
  await ask(page, "198.51.100.1", blocked!);
  await expect(answer(page).locator("dd").nth(1)).toHaveText(en["nextHop.BLOCKED"]);
  await expect(answer(page).locator("dd").nth(2)).toHaveText("unknown");
  await ask(page, "192.0.2.1", noRoute!);
  await expect(answer(page)).toContainText("has no route to this address");
  await page.getByLabel(en["lookup.target"]).fill("2.0.0.0/24");
  await expect(answer(page)).toHaveCount(0);
  await setNative(page, { route: { code: "INVALID_ADDRESS" } });
  await page.getByLabel(en["lookup.target"]).press("Enter");
  await expect(page.getByRole("alert")).toContainText("Enter one IPv4 address");
});

test("copies are hidden until asked for, and they can be many", async ({ page }) => {
  await openRoutes(page);
  const copy = routes.at(-1)!;
  const many = Array.from({ length: 500 }, (_, index) => ({
    ...copy,
    destination: `203.0.${index >> 8}.${index & 255}`,
  }));
  await setNative(page, { routes: [...routes.slice(0, 3), ...many] });
  await button(page, "Read again").click();
  await expect(page.locator("[data-route]")).toHaveCount(3);
  await page.getByLabel("Show copies for single addresses (500)").check();
  await expect(page.locator("[data-route]")).toHaveCount(503);
  await expectNoClippedControls(page);
});

test("a table that cannot be read is not shown as empty", async ({ page }) => {
  await openRoutes(page);
  await setNative(page, { routes: { code: "READ_FAILED", osError: 1 }, neighbors: [] });
  await button(page, "Read again").click();
  await expect(page.getByRole("alert")).toContainText("OS error 1");
  await expect(page.locator(".routes")).not.toContainText(en["routes.none"]);
  await expect(page.locator(".routes")).toContainText("says nothing about which devices are on");
});
