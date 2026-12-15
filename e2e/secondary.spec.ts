import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import {
  secondaryPlans,
  secondaryReports,
  secondaryStates,
} from "../src/lib/contracts.samples";
import type {
  Ownership,
  SecondaryOverview,
  SecondaryPlan,
  SecondaryReport,
} from "../src/lib/contracts";
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

// The native side is a fake, so nothing here can add an address. The plans, reports and
// records were written by Rust from test values.

const adapters = [
  adapter({ ipv4: [{ address: "192.168.1.77", prefix: 24 }] }),
  adapter({ bsdName: "en0", kind: "WIFI", fingerprint: "wifi/02:00:00:00:00:03" }),
  adapter({ bsdName: "utun4", kind: "VPN", fingerprint: null }),
];
const [toAdd, toRemove, unknownPlan] = secondaryPlans as [
  SecondaryPlan,
  SecondaryPlan,
  SecondaryPlan,
];
const reports = secondaryReports as SecondaryReport[];
const states = secondaryStates as SecondaryOverview[];
const locked = states[0]!;
const verified: SecondaryOverview = { ...locked, writeVerified: true };
const withOwnership = (ownership: Ownership) =>
  states.find((state) => state.ownership === ownership)!;

const row = (page: Page, name: string) => page.locator(`tr[data-adapter="${name}"]`);
const check = (page: Page) => page.getByRole("button", { name: "Check address" });
const result = (page: Page) => page.getByTestId("secondary-result");
const record = (page: Page) => page.getByRole("group", { name: "Address added by TRACE" });

async function openSecondary(page: Page) {
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await row(page, "en7").click();
  await page.getByRole("tab", { name: "Secondary IP" }).click();
}

test.beforeEach(({ page }) => failOnErrors(page));

test("an added address shows what stays and what changes", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { secondary: verified, secondaryPlan: toAdd, secondaryReport: reports[0]! });
  await openSecondary(page);
  await expect(page.getByLabel("Secondary IPv4 address")).toHaveValue("");
  await expect(page.getByRole("tabpanel")).toContainText("does not guess it");
  await expectNoClippedControls(page);
  await screenshot(page, info, "form");
  await page.getByLabel("Secondary IPv4 address").fill("2.0.0.53/24");
  await page.getByLabel("Destination device").fill("2.0.0.5");
  await check(page).click();
  expect((await commands(page, "plan_secondary")).map(({ args }) => args)).toEqual([
    { request: { interface: "en7", address: "2.0.0.53/24", target: "2.0.0.5" } },
  ]);

  await expect(page.getByTestId("diff").locator("tbody tr")).toHaveText([
    "Addresses192.168.1.77/24192.168.1.77/24, 2.0.0.53/24",
    "Connected subnetnone2.0.0.0/24",
    "IPv4 methodDHCPDHCP",
    "Router192.168.1.1192.168.1.1",
    "Default routeen0en0",
    "DNS servers172.16.0.1172.16.0.1",
  ]);
  await expect(page.getByTestId("diff").locator(".changed")).toHaveCount(2);
  const warnings = page.getByTestId("warnings");
  for (const text of [
    "does not show that it is free",
    "public address",
    "“Dock LAN”",
    "Screen Sharing",
    "“OLKIV TRACE 2.0.0.53”",
    "asks for an administrator",
    "not been tested on hardware",
  ]) {
    await expect(warnings).toContainText(text);
  }
  await expect(page.getByTestId("write-lock")).toHaveCount(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "plan");
  expect(await commands(page, "apply_secondary")).toEqual([]);

  await setNative(page, { secondary: withOwnership("IN_USE") });
  await page.getByRole("button", { name: "Add address" }).click();
  expect((await commands(page, "apply_secondary")).map(({ args }) => args)).toEqual([
    { token: toAdd.token },
  ]);
  await expect(result(page)).toContainText("next to the original ones");
  await expect(result(page)).toContainText("192.168.1.77/24, 2.0.0.53/24");
  await expect(result(page)).toContainText("does not show that a device can be reached");
  await expectNoClippedControls(page);
  await screenshot(page, info, "result");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(record(page)).toBeVisible();
  // The Static/DHCP change was never involved.
  expect(await commands(page, "plan_change")).toEqual([]);
  expect(await commands(page, "apply_change")).toEqual([]);
});

test("without a verified way to write, the addition is locked", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { secondary: locked, secondaryPlan: toAdd });
  await openSecondary(page);
  await check(page).click();
  await expect(page.getByTestId("write-lock")).toContainText("Locked");
  await expect(page.getByRole("button", { name: "Add address" })).toBeDisabled();
  const manual = page.getByRole("region", { name: "To add it by hand" });
  await expect(manual).toContainText("IP address 2.0.0.53, subnet mask 255.255.255.0");
  await expectNoClippedControls(page);
  await screenshot(page, info, "locked");
  expect(await commands(page, "apply_secondary")).toEqual([]);
});

test("an address from an earlier start is removed only after a confirmation", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, {
    // A removal does not need the lock to be open.
    secondary: { ...withOwnership("IN_USE"), writeVerified: false },
    secondaryPlan: toRemove,
    secondaryReport: reports[5]!,
  });
  await openSecondary(page);
  await expect(record(page)).toContainText("2.0.0.53/24 · en7 · USB LAN");
  await expect(record(page)).toContainText("TRACE removes nothing on its own");
  await expect(record(page)).not.toContainText("did not end cleanly");
  await expect(check(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Forget this address" })).toHaveCount(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "record");
  for (const name of ["plan_secondary_removal", "apply_secondary", "forget_secondary"]) {
    expect(await commands(page, name)).toEqual([]);
  }

  await page.getByRole("button", { name: "Check removal" }).click();
  await expect(page.getByTestId("diff").locator("tbody tr").first()).toHaveText(
    "Addresses192.168.1.77/24, 2.0.0.53/24192.168.1.77/24",
  );
  await expect(page.getByTestId("warnings")).toContainText("relay that uses the address is stopped first");
  await expectNoClippedControls(page);
  await screenshot(page, info, "removal");
  await setNative(page, { secondary: verified });
  await page.getByRole("button", { name: "Remove address" }).click();
  await expect(result(page)).toContainText("The address is gone");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(check(page)).toBeVisible();
});

test("unclear ownership offers no removal", async ({ page }, info) => {
  await open(page, null, adapters);
  for (const ownership of [
    "NOT_FOUND",
    "CHANGED",
    "ADAPTER_MISSING",
    "ADAPTER_CHANGED",
    "UNKNOWN",
  ] as const) {
    await setNative(page, { secondary: withOwnership(ownership) });
    await page.getByRole("button", { name: "Free-D capture" }).click();
    await openSecondary(page);
    await expect(page.getByTestId("ownership")).not.toBeEmpty();
    await expect(page.getByRole("button", { name: "Check removal" })).toBeDisabled();
    const forget = page.getByRole("button", { name: "Forget this address" });
    await expect(forget).toHaveCount(ownership === "UNKNOWN" ? 0 : 1);
    if (ownership === "ADAPTER_CHANGED") await screenshot(page, info, "unclear");
  }
  await expect(record(page)).toContainText("did not end cleanly");

  await setNative(page, { secondary: withOwnership("CHANGED") });
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await openSecondary(page);
  await page.getByRole("button", { name: "Forget this address" }).click();
  await page.getByRole("button", { name: "Not yet" }).click();
  await page.getByRole("button", { name: "Forget this address" }).click();
  expect(await commands(page, "forget_secondary")).toEqual([]);
  await page.getByRole("button", { name: "Forget it, change nothing" }).click();
  await expect(check(page)).toBeVisible();
  expect(await commands(page, "apply_secondary")).toEqual([]);
});

test("each result says what is certain", async ({ page }) => {
  await open(page, null, adapters);
  await setNative(page, { secondary: verified, secondaryPlan: unknownPlan });
  await openSecondary(page);
  const texts: Record<string, string> = {
    ADDED: "next to the original ones",
    NOT_ADDED: "No address was added. macOS reported error 1001",
    "ADD_FAILED VERIFIED": "the original state is in place",
    "ADD_FAILED FAILED": "could NOT be taken back",
    "ADD_FAILED UNKNOWN": "unknown whether the address is still there",
    "REMOVAL VERIFIED": "The address is gone",
    "REMOVAL FAILED": "could NOT be removed",
    "REMOVAL UNKNOWN": "unknown whether the address is gone",
  };
  const seen = new Set<string>();
  for (const report of reports) {
    const status =
      report.outcome === "ADD_FAILED"
        ? ` ${report.removal.status}`
        : report.outcome === "REMOVAL"
          ? ` ${report.result.status}`
          : "";
    const name = report.outcome + status;
    seen.add(name);
    await setNative(page, { secondaryReport: report });
    await check(page).click();
    await expect(page.getByTestId("diff")).toContainText("DNS serversunknownunknown");
    await page.getByRole("button", { name: "Add address" }).click();
    await expect(result(page)).toContainText(texts[name]!);
    if (report.recordError) await expect(result(page)).toContainText("could not be stored");
    await page.getByRole("button", { name: "Done" }).click();
  }
  expect([...seen].sort()).toEqual(Object.keys(texts).sort());
});

test("a refusal, another kind of adapter and an expired plan add nothing", async ({ page }) => {
  await page.clock.install();
  await open(page, null, adapters);
  await setNative(page, {
    secondary: verified,
    secondaryPlan: { code: "ADDRESS_IN_USE", interface: "en0" },
  });
  await openSecondary(page);
  await check(page).click();
  await expect(page.getByRole("alert")).toContainText("en0 of this Mac already has this address");
  await setNative(page, {
    secondaryPlan: toAdd,
    secondaryReport: { code: "REFUSED", reason: "PERMISSION_DENIED" },
  });
  await check(page).click();
  await page.getByRole("button", { name: "Add address" }).click();
  await expect(page.getByRole("alert")).toContainText("macOS did not give permission");
  await expect(result(page)).toHaveCount(0);

  await check(page).click();
  await page.clock.runFor(61_000);
  await expect(page.getByRole("button", { name: "Add address" })).toBeDisabled();
  for (const name of ["en0", "utun4"]) {
    await row(page, name).click();
    await expect(page.getByRole("tabpanel")).toContainText("Locked: TRACE never changes");
    await expect(check(page)).toHaveCount(0);
  }
});

test("a damaged record is named", async ({ page }) => {
  await open(page, null, adapters);
  await setNative(page, { secondary: states[1]! });
  await openSecondary(page);
  await expect(page.getByText("/secondary-address.damaged-1.json")).toBeVisible();
});

test("a running capture is held and no other can start meanwhile", async ({ page }) => {
  await open(page, null, adapters);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await setNative(page, { secondary: verified, secondaryPlan: toAdd, secondaryReport: null });
  await openSecondary(page);
  await check(page).click();
  await expect(page.getByTestId("warnings")).toContainText("running capture is held");
  await page.getByRole("button", { name: "Add address" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Changing the adapter" })).toBeVisible();
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await page.getByRole("button", { name: "Stop" }).click();
  await expect(page.getByRole("button", { name: "Start" })).toBeDisabled();
});
