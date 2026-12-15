import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { changePlans, changeReports, changeStates } from "../src/lib/contracts.samples";
import type { ChangePlan, ChangeReport, ChangeState } from "../src/lib/contracts";
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative, start } from "./native";

// The native side is a fake, so nothing here can change an adapter. The plans, reports
// and records were written by Rust from test values.

const service = {
  id: "8D6C",
  name: "USB LAN",
  enabled: true,
  ipv4Method: "STATIC" as const,
  staticIpv4: [{ address: "2.0.0.10", prefix: 24 }],
  staticRouter: "2.0.0.1",
};
const adapters = [
  adapter({ services: [service] }),
  adapter({ bsdName: "en0", kind: "WIFI", fingerprint: "wifi/02:00:00:00:00:03" }),
  adapter({ bsdName: "utun4", kind: "VPN", fingerprint: null }),
];
const plans = changePlans as ChangePlan[];
const [toStatic, toDhcp, recovery] = plans as [ChangePlan, ChangePlan, ChangePlan];
const reports = changeReports as ChangeReport[];
const states = changeStates as ChangeState[];
const applied = states.find((state) => state.lastChange?.state === "APPLIED")!;
const settled: ChangeState = { ...applied, damagedRecord: null };
const interrupted = states.find((state) => state.recovery?.current === "DESIRED")!;

const row = (page: Page, name: string) => page.locator(`tr[data-adapter="${name}"]`);
const confirm = (page: Page) => page.getByRole("group", { name: "Confirm" });
const result = (page: Page) => page.getByTestId("change-result");
const check = (page: Page) => page.getByRole("button", { name: "Check change" });

async function openChange(page: Page) {
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await row(page, "en7").click();
  await page.getByRole("button", { name: "Change settings" }).click();
}

async function planStatic(page: Page) {
  await page.getByLabel("IPv4 address", { exact: true }).fill("10.20.0.5/16");
  await check(page).click();
  await expect(confirm(page)).toBeVisible();
}

test.beforeEach(({ page }) => failOnErrors(page));

test("a change shows the difference and needs two approvals", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { plan: toStatic, changeReport: reports[0]!, changeState: settled });
  await openChange(page);
  await expect(page.getByLabel("IPv4 address", { exact: true })).toHaveValue("");
  await expectNoClippedControls(page);
  await screenshot(page, info, "form");
  await planStatic(page);
  expect((await commands(page, "plan_change")).map(({ args }) => args)).toEqual([
    {
      request: {
        interface: "en7",
        settings: { method: "STATIC", address: "10.20.0.5/16", router: null },
      },
    },
  ]);

  await expect(page.getByTestId("diff").locator("tbody tr")).toHaveText([
    "IPv4 methodStaticStatic",
    "IPv4 address2.0.0.1010.20.0.5",
    "Subnet mask255.255.255.0 (/24)255.255.0.0 (/16)",
    "Router2.0.0.1none",
    "In use2.0.0.10/24read back afterwards",
  ]);
  await expect(page.getByTestId("diff").locator(".changed")).toHaveCount(3);
  const warnings = page.getByTestId("warnings");
  for (const text of [
    "DNS servers",
    "public address",
    "“Dock LAN”",
    "en0 uses the same subnet",
    "Screen Sharing",
    "asks for an administrator",
    "not been tested on hardware",
  ]) {
    await expect(warnings).toContainText(text);
  }
  await expect(warnings).not.toContainText("running capture");

  const apply = page.getByRole("button", { name: "Apply change" });
  await expect(apply).toBeDisabled();
  await page.getByLabel("I accept that this adapter loses its router").check();
  await expect(apply).toBeEnabled();
  await expectNoClippedControls(page);
  await screenshot(page, info, "plan");
  expect(await commands(page, "apply_change")).toEqual([]);
  await apply.click();
  expect((await commands(page, "apply_change")).map(({ args }) => args)).toEqual([
    { token: toStatic.token, defaultRouteApproved: true },
  ]);

  await expect(result(page)).toContainText("uses the new address");
  await expect(result(page)).toContainText("does not show that a device can be reached");
  const manual = page.getByRole("region", { name: "To go back by hand" });
  await expect(manual).toContainText("IP address 2.0.0.10, subnet mask 255.255.255.0, router 2.0.0.1");
  await expectNoClippedControls(page);
  await screenshot(page, info, "result");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(check(page)).toBeVisible();
});

test("a plan is withdrawn, expires and is not applied on its own", async ({ page }) => {
  await page.clock.install();
  await open(page, null, adapters);
  await setNative(page, { plan: toDhcp });
  await openChange(page);
  await page.getByLabel("IPv4 method").selectOption("DHCP");
  await expect(page.getByLabel("IPv4 address", { exact: true })).toHaveCount(0);
  await check(page).click();
  await expect(page.getByTestId("diff")).toContainText("from the DHCP server");
  await page.getByRole("button", { name: "Discard" }).click();
  await expect(confirm(page)).toHaveCount(0);

  await check(page).click();
  await row(page, "en0").click();
  await expect(confirm(page)).toHaveCount(0);
  await row(page, "en7").click();
  await check(page).click();
  await page.getByLabel("I accept").check();
  const apply = page.getByRole("button", { name: "Apply change" });
  await page.clock.runFor(58_000);
  await expect(apply).toBeEnabled();
  await page.clock.runFor(3_000);
  await expect(apply).toBeDisabled();
  expect(await commands(page, "apply_change")).toEqual([]);
});

test("Wi-Fi, VPN and no selection offer no change", async ({ page }) => {
  await open(page, null, adapters);
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "IP settings" }).click();
  await expect(page.getByText("Select a physical Ethernet adapter above.")).toBeVisible();
  for (const name of ["en0", "utun4"]) {
    await row(page, name).click();
    await expect(page.getByRole("tabpanel")).toContainText("Locked: TRACE never changes");
    await expect(check(page)).toHaveCount(0);
  }
  await row(page, "en7").click();
  await expect(check(page)).toBeVisible();
});

test("a refusal says that nothing was changed", async ({ page }) => {
  await open(page, null, adapters);
  await setNative(page, { plan: { code: "SUBNET_OVERLAP", interface: "utun4" } });
  await openChange(page);
  await check(page).click();
  await expect(page.getByRole("alert")).toContainText("utun4 already uses this subnet");
  await setNative(page, {
    plan: plans[3]!,
    changeReport: { code: "REFUSED", reason: "PERMISSION_DENIED" },
  });
  await check(page).click();
  await page.getByRole("button", { name: "Restore settings" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "Nothing was changed. macOS did not give permission.",
  );
  await expect(result(page)).toHaveCount(0);
});

test("each result says what is certain", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { plan: plans[3]!, changeState: settled });
  await openChange(page);
  const texts: Record<string, string> = {
    STATIC_IN_USE: "uses the new address",
    DHCP_WITH_LEASE: "reports a lease",
    DHCP_WITHOUT_LEASE: "no server gave a lease",
    NOT_APPLIED: "Nothing was changed. macOS reported error 1001",
    "FAILED VERIFIED": "The original settings are back in use.",
    "FAILED FAILED": "could NOT be restored",
    "FAILED UNKNOWN": "It is unknown whether the original settings are back.",
    "RECOVERY VERIFIED": "saved and in use again",
    "RECOVERY FAILED": "could NOT be restored",
    "RECOVERY UNKNOWN": "It is unknown",
  };
  const seen = new Set<string>();
  for (const report of reports) {
    const back =
      report.outcome === "FAILED"
        ? ` ${report.rollback.status}`
        : report.outcome === "RECOVERY"
          ? ` ${report.result.status}`
          : "";
    const name = report.outcome + back;
    seen.add(name);
    await setNative(page, { changeReport: report });
    await check(page).click();
    await page.getByRole("button", { name: "Restore settings" }).click();
    await expect(result(page)).toContainText(texts[name]!);
    await expect(page.getByRole("region", { name: "To go back by hand" })).toBeVisible();
    if (report.recordError) await expect(result(page)).toContainText("could not be stored");
    if (name === "FAILED UNKNOWN") await screenshot(page, info, "rollback-unknown");
    await page.getByRole("button", { name: "Done" }).click();
  }
  expect([...seen].sort()).toEqual(Object.keys(texts).sort());
});

test("an interrupted change is offered for recovery and never recovered on its own", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { changeState: interrupted, plan: recovery, changeReport: reports[7]! });
  await openChange(page);
  const offer = page.getByRole("group", { name: "did not end cleanly" });
  await expect(offer).toContainText("has the settings of that change now");
  await expect(offer).toContainText("IP address 2.0.0.10, subnet mask 255.255.255.0, router 2.0.0.1");
  await expect(check(page)).toHaveCount(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "recovery");
  for (const name of ["plan_recovery", "apply_change", "dismiss_recovery"]) {
    expect(await commands(page, name)).toEqual([]);
  }

  await offer.getByRole("button", { name: "Keep as it is" }).click();
  await offer.getByRole("button", { name: "Not yet" }).click();
  await offer.getByRole("button", { name: "Check recovery" }).click();
  await page.getByLabel("I accept that this adapter may become the default route").check();
  await setNative(page, { changeState: settled });
  await page.getByRole("button", { name: "Restore settings" }).click();
  await expect(result(page)).toContainText("in use again");
  await page.getByRole("button", { name: "Done" }).click();

  await setNative(page, { changeState: interrupted });
  await page.getByRole("tab", { name: "Profiles" }).click();
  await page.getByRole("tab", { name: "IP settings" }).click();
  await offer.getByRole("button", { name: "Keep as it is" }).click();
  await offer.getByRole("button", { name: "Forget the recovery" }).click();
  await expect(offer).toHaveCount(0);
  expect(await commands(page, "dismiss_recovery")).toHaveLength(1);
});

test("nothing can be recovered without the adapter or without a need", async ({ page }) => {
  await open(page, null, adapters);
  for (const state of states.filter(({ recovery }) => recovery)) {
    const { current } = state.recovery!;
    await setNative(page, { changeState: state });
    await page.getByRole("button", { name: "Free-D capture" }).click();
    await openChange(page);
    const button = page.getByRole("button", { name: "Check recovery" });
    if (current === "ORIGINAL" || current === "ADAPTER_MISSING") await expect(button).toBeDisabled();
    else await expect(button).toBeEnabled();
  }
  await setNative(page, { changeState: applied });
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await openChange(page);
  await expect(page.getByText("/adapter-change.damaged-1.json")).toBeVisible();
});

test("a running capture is held during the change and its gap is shown", async ({ page }, info) => {
  await open(page, null, adapters);
  await start(page, { interface: "en7" });
  const capture = new Capture(page);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await setNative(page, { plan: plans[3]!, changeReport: null });
  await openChange(page);
  await check(page).click();
  await expect(page.getByTestId("warnings")).toContainText("running capture is held");
  await page.getByRole("button", { name: "Restore settings" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Changing the adapter" })).toBeVisible();

  const from = { fromMs: 100, toMs: null };
  await capture.deliver([], { state: { state: "PAUSED" }, gaps: [from] });
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await expect(page.locator(".toolbar .live")).toHaveText("HELD");
  await expect(page.locator('[data-status="HELD"]')).toContainText("goes on by itself");
  await expect(page.getByTestId("gaps")).toHaveCount(0);

  const gaps = [{ fromMs: 100, toMs: 3350 }];
  await capture.deliver([samples.valid], { streams: { valid: {} }, gaps });
  await expect(page.locator(".toolbar .live")).toHaveText("CAPTURING");
  await expect(page.getByTestId("gaps")).toContainText("did not listen for 3.3 s");
  await screenshot(page, info, "gap");
  await page.getByRole("button", { name: "Stop" }).click();
  // A capture started now would not be held.
  await expect(page.getByRole("button", { name: "Start" })).toBeDisabled();
});
