import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { scanReports } from "../src/lib/contracts.samples";
import type { Adapter, ScanOffer, ScanReport } from "../src/lib/contracts";
import { expectNoClippedControls, expectWholeCells, failOnErrors, screenshot } from "./checks";
import { adapter, commands, open, setNative } from "./native";

// All addresses and adapters here are test values. The native side is a fake.

const service = {
  id: "S1",
  name: "Stage LAN",
  enabled: true,
  ipv4Method: "STATIC",
  staticIpv4: [{ address: "2.0.0.10", prefix: 24 }],
  staticRouter: null,
} satisfies Adapter["services"][number];

const adapters: Adapter[] = [
  adapter({ services: [service] }),
  adapter({
    bsdName: "en0",
    hardwareName: "Wi-Fi",
    kind: "WIFI",
    mac: "02:00:00:00:00:02",
    hardwareMac: "02:00:00:00:00:03",
    speedBps: null,
    ipv4: [{ address: "10.1.2.3", prefix: 16 }],
    gateway: "10.1.0.1",
    defaultRoute: true,
    fingerprint: "wifi/02:00:00:00:00:03",
    services: [{ ...service, id: "S2", name: "Wi-Fi", ipv4Method: "DHCP", staticIpv4: [] }],
  }),
  adapter({
    bsdName: "utun4",
    hardwareName: null,
    kind: "VPN",
    link: "UNKNOWN",
    speedBps: null,
    ipv4: [{ address: "10.9.0.2", prefix: 32 }],
    fingerprint: null,
    services: [{ ...service, id: "S3", name: "Office VPN", ipv4Method: "OTHER", staticIpv4: [] }],
  }),
  adapter({
    bsdName: "lo0",
    hardwareName: null,
    kind: "VIRTUAL",
    mac: null,
    hardwareMac: null,
    link: "UNKNOWN",
    speedBps: null,
    ipv4: [{ address: "127.0.0.1", prefix: 8 }],
    fingerprint: null,
  }),
  adapter({
    bsdName: "en9",
    present: false,
    hardwareName: "Dock LAN",
    mac: null,
    link: "UNKNOWN",
    speedBps: null,
    ipv4: [],
    fingerprint: "ethernet/02:00:00:00:00:09",
    services: [{ ...service, id: "S4", name: "Dock LAN", ipv4Method: "DHCP", staticIpv4: [] }],
  }),
  adapter({ bsdName: "awdl0", kind: "VIRTUAL", hardwareName: null, ipv4: [], fingerprint: null }),
];

/** 2.0.0.0/24 as Rust offers it when this Mac is 2.0.0.10. */
const offer: ScanOffer = {
  token: "00c0ffee00c0ffee",
  interface: "en7",
  addresses: Array.from({ length: 254 }, (_, index) => `2.0.0.${index + 1}`).filter(
    (address) => address !== "2.0.0.10",
  ),
  excluded: ["2.0.0.0", "2.0.0.10", "2.0.0.255"],
  expiresInSeconds: 60,
};
// Written by Rust: one result for each kind of evidence.
const running = scanReports[0] as ScanReport;

const row = (page: Page, name: string) => page.locator(`tr[data-adapter="${name}"]`);
const inspector = (page: Page) => page.getByRole("complementary", { name: "Adapter inspector" });
const approval = (page: Page) => page.getByRole("group", { name: "Approve before" });
const editor = (page: Page) => page.getByRole("form", { name: "Profile editor" });

async function openNetwork(page: Page) {
  await open(page, null, adapters);
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Network", exact: true })).toBeVisible();
}

async function checkRange(page: Page, range = "2.0.0.0/24") {
  await page.getByLabel("Scan a range").fill(range);
  await page.getByRole("button", { name: "Check range" }).click();
}

test.beforeEach(({ page }) => failOnErrors(page));

test("adapters are listed with the state in use, and only Ethernet is not locked", async ({ page }, info) => {
  await openNetwork(page);
  await expect(page.locator("tr[data-adapter]")).toHaveCount(5);
  await expect(row(page, "en7").locator("td")).toHaveText([
    "en7 Stage LAN",
    "Ethernet",
    "UP",
    "1 Gbps",
    "2.0.0.10/24",
    "Static",
    "On approval",
  ]);
  for (const [name, kind] of [
    ["en0", "Wi-Fi"],
    ["utun4", "VPN"],
    ["lo0", "virtual"],
  ] as const) {
    await expect(row(page, name)).toContainText("Locked");
    await row(page, name).click();
    await expect(inspector(page)).toContainText(new RegExp(`Locked: .*${kind}`));
    await expect(inspector(page).getByRole("button", { name: "Change settings" })).toBeDisabled();
  }
  await expect(row(page, "en9")).toContainText("NOT PRESENT");
  await row(page, "en9").click();
  await expect(inspector(page).getByTestId("current")).toContainText("Not plugged in");
  await expect(inspector(page).getByRole("button", { name: "Change settings" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Check range" })).toBeDisabled();

  await expect(row(page, "awdl0")).toHaveCount(0);
  await page.getByLabel("Show system interfaces (1)").check();
  await expect(row(page, "awdl0")).toBeVisible();
  await page.getByLabel("Show system interfaces (1)").uncheck();

  await row(page, "en7").getByRole("button").press("Enter");
  await expect(inspector(page).getByTestId("current").locator("dd")).toHaveText([
    "1 Gbps",
    "2.0.0.10/24",
    "255.255.255.0",
    "unknown",
    "no",
  ]);
  await expect(inspector(page).getByTestId("saved").locator("dd")).toHaveText([
    "Stage LAN",
    "yes",
    "Static",
    "2.0.0.10/24",
    "255.255.255.0",
    "none",
  ]);
  await expect(inspector(page).getByRole("button", { name: "Change settings" })).toBeEnabled();
  await expect(page.locator(".heading-meta strong")).toHaveText(/^\d\d:\d\d:\d\d$/);
  await expectNoClippedControls(page);
  await expectWholeCells(page, ".adapters");
  await screenshot(page, info, "adapters");

  // The smallest window the app allows.
  // The smallest window, less the 32 px of its title bar.
  await page.setViewportSize({ width: 1120, height: 668 });
  // The side panels give way only after the window has its new size.
  const mainWidth = async () => (await page.locator(".main").boundingBox())!.width;
  await expect.poll(mainWidth).toBeGreaterThanOrEqual(640);
  await expectNoClippedControls(page);
  // The last tab is the first one to leave the panel.
  const right = async (selector: string) => {
    const { x, width } = (await page.locator(selector).last().boundingBox())!;
    return x + width;
  };
  expect(await right(".main .tabs button")).toBeLessThanOrEqual(await right(".main .tablepanel"));
  await screenshot(page, info, "adapters-smallest");
});

test("an unplugged adapter leaves the inspector, and one with its name does not replace it", async ({ page }) => {
  await openNetwork(page);
  await row(page, "en7").click();
  await expect(inspector(page)).toContainText("02:00:00:00:00:01");
  const other = adapter({ fingerprint: "ethernet/02:00:00:00:00:77", mac: "02:00:00:00:00:77" });
  await setNative(page, { adapters: [other] });
  await expect(inspector(page)).toContainText("no longer lists the selected adapter");
  await expect(page.getByRole("button", { name: "Check range" })).toBeDisabled();
});

test("a scan cannot start without approval", async ({ page }, info) => {
  await openNetwork(page);
  await expect(page.getByRole("button", { name: "Check range" })).toBeDisabled();
  await row(page, "en7").click();
  await setNative(page, { offer, report: { ...running, results: [] } });

  await page.locator(".chip").click();
  await expect(page.getByLabel("Scan a range")).toHaveValue("2.0.0.10/24");
  await checkRange(page);
  expect((await commands(page, "offer_scan")).map(({ args }) => args)).toEqual([
    { request: { interface: "en7", range: "2.0.0.0/24" } },
  ]);
  await expect(approval(page).locator("dd")).toHaveText([
    "en7",
    "2.0.0.1–2.0.0.9, 2.0.0.11–2.0.0.254",
    "2.0.0.0, 2.0.0.10, 2.0.0.255",
  ]);
  await expect(approval(page)).toContainText("Addresses (253)");
  await expectNoClippedControls(page);
  await screenshot(page, info, "approval");

  // Enter asks again, and an edit, another adapter or Discard takes the approval away.
  await page.getByLabel("Scan a range").press("Enter");
  await expect.poll(async () => (await commands(page, "offer_scan")).length).toBe(2);
  await expect(approval(page)).toBeVisible();
  await page.getByLabel("Scan a range").fill("2.0.0.0/25");
  await expect(approval(page)).toHaveCount(0);
  await checkRange(page);
  await row(page, "en0").click();
  await expect(approval(page)).toHaveCount(0);
  await row(page, "en7").click();
  await checkRange(page);
  await approval(page).getByRole("button", { name: "Discard" }).click();
  await expect(approval(page)).toHaveCount(0);
  expect(await commands(page, "start_scan")).toEqual([]);

  await checkRange(page);
  await approval(page).getByRole("button", { name: "Approve and probe (253)" }).click();
  await expect(page.getByTestId("scan-state")).toHaveText("RUNNING");
  expect((await commands(page, "start_scan")).map(({ args }) => args)).toEqual([
    { token: offer.token },
  ]);
  await expect(approval(page)).toHaveCount(0);
});

test("an approval expires on the screen", async ({ page }) => {
  await page.clock.install();
  await openNetwork(page);
  await row(page, "en7").click();
  await setNative(page, { offer });
  await checkRange(page);
  const approve = approval(page).getByRole("button", { name: "Approve" });
  await page.clock.runFor(58_000);
  await expect(approve).toBeEnabled();
  await page.clock.runFor(3_000);
  await expect(approve).toBeDisabled();
  await expect(approval(page)).toContainText("Expired");
  expect(await commands(page, "start_scan")).toEqual([]);
});

test("results show their evidence and time, and a silent address stays unknown", async ({ page }, info) => {
  await openNetwork(page);
  await row(page, "en7").click();
  await setNative(page, { offer, report: running });
  await checkRange(page);
  await approval(page).getByRole("button", { name: "Approve" }).click();

  const result = (host: number) => page.locator(`tr[data-address="2.0.0.${host}"]`);
  await expect(result(1)).toContainText("Replied");
  await expect(result(1)).toContainText("≤ 0.42 ms");
  await expect(result(1)).toContainText("02:00:00:00:00:05 · new");
  await expect(result(2)).toContainText("ARP only");
  await expect(result(3)).toContainText("No reply within 1 s");
  await expect(result(3)).toContainText("known before");
  await expect(result(4)).toContainText("OS error 65");
  await expect(result(6)).toContainText("Not probed");
  for (const host of [3, 4, 5, 6]) {
    await expect(result(host).locator(".cell-tag")).toHaveText("Unknown");
    await expect(result(host).locator("td").nth(3)).toHaveText("—");
  }
  for (const host of [1, 2, 3, 4, 5, 6]) {
    await expect(result(host).locator("td").last()).toHaveText(/^\d\d:\d\d:\d\d\.\d{3}$/);
  }
  const results = page.getByTestId("results");
  await expect(results).toContainText("6 of 6 addresses settled · replied 1, ARP only 1, unknown 4");
  await expect(results).toContainText("does not mean that an address is free");
  await expect(page.getByRole("button", { name: "Check range" })).toBeDisabled();
  await expectNoClippedControls(page);
  await expectWholeCells(page, ".results");
  await screenshot(page, info, "results");

  // The scan goes on while another screen is open.
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("button", { name: "Cancel scan" }).click();
  await expect(page.getByTestId("scan-state")).toHaveText("CANCELLED");
  const polls = (await commands(page, "scan_report")).length;
  await page.waitForTimeout(600);
  expect((await commands(page, "scan_report")).length).toBe(polls);
  await expect(page.getByRole("button", { name: "Check range" })).toBeEnabled();
});

test("a scan that stops early says why", async ({ page }) => {
  await openNetwork(page);
  await row(page, "en7").click();
  const error = { code: "NOT_DIRECT", address: "2.0.0.9" } as const;
  const [replied, , silent] = running.results;
  const results = [
    { ...silent!, address: "2.0.0.20" },
    { ...silent!, address: "2.0.0.3" },
    { ...replied!, address: "2.0.0.100" },
  ];
  await setNative(page, { offer, report: { ...running, results, state: "FAILED", error } });
  await checkRange(page);
  await approval(page).getByRole("button", { name: "Approve" }).click();
  await expect(page.getByTestId("scan-state")).toHaveText("STOPPED EARLY");
  await expect(page.getByTestId("results")).toContainText("2.0.0.9 directly");
  // Answers come first, then the order of the addresses.
  await expect(page.locator("tr[data-address] td:first-child")).toHaveText([
    "2.0.0.100",
    "2.0.0.3",
    "2.0.0.20",
  ]);
});

test("a ping takes one address and needs an approval too", async ({ page }, info) => {
  await openNetwork(page);
  await row(page, "en7").click();
  const single = { ...offer, addresses: ["2.0.0.5"], excluded: [] };
  const answer = running.results[0]!;
  await setNative(page, {
    offer: single,
    report: {
      ...running,
      state: "COMPLETED",
      targetCount: 1,
      results: [{ ...answer, address: "2.0.0.5" }],
    },
  });
  const target = page.getByLabel("Ping one device");
  for (const text of ["", "2.0.0.0/24"]) {
    await target.fill(text);
    await page.getByRole("button", { name: "Check ping" }).click();
    await expect(page.getByRole("alert")).toContainText("Enter one IPv4 address");
  }
  expect(await commands(page, "offer_scan")).toEqual([]);

  await target.fill("2.0.0.5");
  await target.press("Enter");
  await expect(approval(page)).not.toContainText("Left out");
  expect(await commands(page, "start_scan")).toEqual([]);
  await approval(page).getByRole("button", { name: "Approve and ping 2.0.0.5" }).click();
  await expect(page.getByTestId("scan-state")).toHaveText("COMPLETED");
  await expect(page.locator('tr[data-address="2.0.0.5"]')).toContainText("Replied");
  await screenshot(page, info, "ping");
});

test("refusals of a check and of a start are explained", async ({ page }) => {
  await openNetwork(page);
  await row(page, "utun4").click();
  await setNative(page, { offer: { code: "VPN_UNSUPPORTED" } });
  await checkRange(page, "10.9.0.0/24");
  await expect(page.getByRole("alert")).toContainText("behind a VPN");
  await expect(approval(page)).toHaveCount(0);

  await row(page, "en7").click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await setNative(page, { offer, scanStartError: { code: "APPROVAL_EXPIRED" } });
  await checkRange(page);
  await approval(page).getByRole("button", { name: "Approve" }).click();
  await expect(page.getByRole("alert")).toContainText("nothing was sent");
  await expect(page.getByTestId("results")).toHaveCount(0);
});

test("editing a profile triggers no adapter command", async ({ page }, info) => {
  await openNetwork(page);
  await page.getByRole("tab", { name: "Profiles" }).click();
  await expect(page.getByText("No profiles saved yet.")).toBeVisible();
  const form = editor(page);
  const save = form.getByRole("button", { name: "Save" });
  await expect(save).toBeDisabled();

  await form.getByLabel("Name", { exact: true }).fill("Stage A");
  await form.getByLabel("Adapter").selectOption({ label: "en7 · Stage LAN" });
  await form.getByLabel("Planned IPv4").fill("10.20.30.40/22");
  await form.getByLabel("Target device").fill("10.20.30.5");
  await form.getByLabel("UDP ports").fill("45127, 6301");
  await form.getByLabel("Expected pps").fill("59.94");
  await form.getByLabel("Camera ID").fill("7");
  await form.getByRole("button", { name: "Add alias" }).click();
  await form.getByRole("button", { name: "Add alias" }).click();
  await form.getByLabel("Address of alias 1").fill("10.20.30.5");
  await form.getByLabel("Name of alias 1").fill("Receiver");
  await expectNoClippedControls(page);
  await screenshot(page, info, "profile");
  await save.click();
  await expect(save).toBeDisabled();
  await expect(page.locator(".profile-list")).toContainText("10.20.30.40/22");
  await expect(form.locator(".alias")).toHaveCount(1);
  const saved = {
    name: "Stage A",
    nic: { fingerprint: "ethernet/02:00:00:00:00:01", label: "en7 · Stage LAN" },
    ipv4: "10.20.30.40/22",
    target: "10.20.30.5",
    ports: [45127, 6301],
    expectedRate: 59.94,
    cameraId: 7,
    aliases: [{ address: "10.20.30.5", name: "Receiver" }],
  };
  expect((await commands(page, "create_profile")).map(({ args }) => args)).toEqual([
    { input: saved },
  ]);

  // Unsaved changes survive another screen and keep other profiles closed.
  await form.getByLabel("Planned IPv4").fill("2.0.0.10/24");
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "Profiles" }).click();
  await expect(form.getByLabel("Planned IPv4")).toHaveValue("2.0.0.10/24");
  await expect(page.getByRole("button", { name: "New profile" })).toBeDisabled();
  await expect(form.getByRole("button", { name: "Load" })).toBeDisabled();
  await form.getByRole("button", { name: "Revert" }).click();
  await expect(form.getByLabel("Planned IPv4")).toHaveValue("10.20.30.40/22");
  await form.getByLabel("Planned IPv4").fill("2.0.0.10/24");
  await save.click();
  await expect(page.locator(".profile-list")).toContainText("2.0.0.10/24");
  expect((await commands(page, "update_profile")).map(({ args }) => args)).toEqual([
    { id: 1, input: { ...saved, ipv4: "2.0.0.10/24" } },
  ]);

  await form.getByRole("button", { name: "Delete" }).click();
  await form.getByRole("button", { name: "Keep" }).click();
  expect(await commands(page, "delete_profile")).toEqual([]);
  await form.getByRole("button", { name: "Delete" }).click();
  await form.getByRole("button", { name: "Delete for good" }).click();
  await expect(page.getByText("No profiles saved yet.")).toBeVisible();

  const called = await page.evaluate(() => window.fakeNative.calls.map(({ command }) => command));
  expect([...new Set(called)].sort()).toEqual([
    "app_info",
    "create_profile",
    "delete_profile",
    "diagnose", // the overview judges the six checks at the start; it reads only
    "list_nics",
    "list_profiles",
    "update_profile",
    "update_settings",
  ]);
});

const stored = (id: number, name: string, nic: string, ports: number[]) => ({
  id,
  profile: {
    name,
    nic: { fingerprint: nic, label: `Adapter of ${name}` },
    ipv4: "2.0.0.10/24",
    target: "2.0.0.1",
    ports,
    expectedRate: 50,
    cameraId: null,
    aliases: [{ address: "2.0.0.1", name: "Robot" }],
  },
});

test("loading a profile fills in fields and starts nothing", async ({ page }) => {
  await open(page, null, adapters);
  await setNative(page, {
    profiles: {
      profiles: [
        stored(1, "Stage A", "ethernet/02:00:00:00:00:01", [45127, 6301]),
        stored(2, "Stage B", "ethernet/02:00:00:00:00:09", [6301]),
      ],
      damagedFile: "/profiles.damaged-1.json",
    },
    offer,
    report: running,
  });
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "Profiles" }).click();
  await expect(page.getByText("/profiles.damaged-1.json")).toBeVisible();
  await page.getByRole("button", { name: "Stage A" }).click();
  await editor(page).getByRole("button", { name: "Load" }).click();
  await expect(page.getByTestId("loaded")).toContainText("port 45127, the first of 2");
  await expect(page.getByLabel("Network interface")).toHaveValue("en7");
  await expect(page.getByLabel("UDP port", { exact: true })).toHaveValue("45127");
  await expect(page.getByLabel("Expected packets per second")).toHaveValue("50");
  await expect(inspector(page)).toContainText("Stage LAN");
  for (const command of ["start_capture", "offer_scan", "start_scan"]) {
    expect(await commands(page, command)).toEqual([]);
  }

  // Aliases of the loaded profile name the results.
  await page.getByRole("tab", { name: "Device search" }).click();
  await expect(page.getByLabel("Ping one device")).toHaveValue("2.0.0.1");
  await checkRange(page);
  await approval(page).getByRole("button", { name: "Approve" }).click();
  await expect(page.locator('tr[data-address="2.0.0.1"]')).toContainText("Robot");
  await expect(page.locator('tr[data-address="2.0.0.2"] td').nth(1)).toHaveText("—");

  await page.getByRole("tab", { name: "Profiles" }).click();
  await editor(page).getByLabel("Camera ID").fill("3");
  await expect(page.getByRole("button", { name: "Stage B" })).toBeDisabled();
  await editor(page).getByRole("button", { name: "Revert" }).click();
  await page.getByRole("button", { name: "Stage B" }).click();
  await editor(page).getByRole("button", { name: "Load" }).click();
  await expect(page.getByTestId("loaded")).toContainText("Adapter of Stage B is not plugged in");
  await expect(page.getByLabel("Network interface")).toHaveValue("");
});

test("a refused profile is explained and stays in the editor", async ({ page }, info) => {
  await openNetwork(page);
  await page.getByRole("tab", { name: "Profiles" }).click();
  const form = editor(page);
  const name = form.getByLabel("Name", { exact: true });
  await name.fill("Stage");
  await form.getByLabel("UDP ports").fill("45127, http");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("alert")).toContainText("“http” is not a UDP port");
  expect(await commands(page, "create_profile")).toEqual([]);

  await form.getByLabel("UDP ports").fill("");
  const reason = { code: "INVALID_IPV4", reason: { code: "INVALID_PREFIX" } } as const;
  await setNative(page, { storeError: { code: "INVALID_PROFILE", reason } });
  await form.getByLabel("Planned IPv4").fill("2.0.0.10");
  await form.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("alert")).toContainText("prefix from 1 to 32");
  await expect(form.getByLabel("Planned IPv4")).toHaveValue("2.0.0.10");
  await expect(name).toHaveValue("Stage");
  await screenshot(page, info, "profile-error");
});
