import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { portOwners, relayPlan, relayStates } from "../src/lib/contracts.samples";
import type { RelayStatus } from "../src/lib/contracts";
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { Capture, adapter, commands, open, samples, setNative } from "./native";

// The native side is a fake, so nothing here can send. The plan and the states were
// written by Rust from the example values of the addendum.

const adapters = [
  adapter({ ipv4: [{ address: "192.168.1.77", prefix: 24 }] }),
  adapter({
    bsdName: "en8",
    hardwareName: "Thunderbolt LAN",
    fingerprint: "ethernet/02:00:00:00:00:02",
    ipv4: [{ address: "2.0.0.53", prefix: 24 }],
  }),
];
const [running, requested, , , lost] = relayStates as RelayStatus[];

const panel = (page: Page) => page.getByRole("tabpanel", { name: "UDP relay" });
const check = (page: Page) => page.getByRole("button", { name: "Check path" });
const relayOn = (page: Page) => page.getByTestId("relay-on");

async function openRelay(page: Page) {
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "UDP relay" }).click();
}

/** Everything the app asked the native side to send or to open. */
async function expectNothingStarted(page: Page) {
  expect(await commands(page, "start_relay")).toEqual([]);
}

async function startExample(page: Page) {
  await openRelay(page);
  await page.getByRole("button", { name: "Load G-Ka example" }).click();
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  return new Capture(page);
}

test.beforeEach(({ page }) => failOnErrors(page));

test("the relay is off and empty until the user fills it in", async ({ page }, info) => {
  await open(page, null, adapters);
  await openRelay(page);
  await expect(page.getByTestId("relay-source")).toContainText("Receive only");
  for (const name of ["Allowed sender", "Send from", "Destination device", "Destination UDP port"]) {
    await expect(panel(page).getByLabel(name)).toHaveValue("");
  }
  await expect(check(page)).toBeDisabled();
  await expect(page.getByTestId("relay-example")).toHaveCount(0);
  await expect(relayOn(page)).toHaveCount(0);
  await expectNoClippedControls(page);
  await screenshot(page, info, "off");

  await page.getByRole("button", { name: "Load G-Ka example" }).click();
  await expect(panel(page).getByLabel("Allowed sender")).toHaveValue("192.168.1.3");
  await expect(page.getByLabel("UDP port", { exact: true })).toHaveValue("20000");
  const notes = page.getByTestId("relay-example");
  await expect(notes).toContainText("have not been confirmed at the site");
  await expect(notes).toContainText("do not give it to this Mac");
  await expect(notes).toContainText("Port 3000 of the XR BOX is its web management, not Free-D");
  await expect(page.getByTestId("web-port")).toHaveCount(0);
  await panel(page).getByLabel("Destination UDP port").fill("3000");
  await expect(page.getByTestId("web-port")).toContainText("not Free-D");
  await expectNoClippedControls(page);
  await screenshot(page, info, "example");
  expect(await commands(page, "start_capture")).toEqual([]);
  expect(await commands(page, "plan_relay")).toEqual([]);
  await expectNothingStarted(page);
});

test("a relay starts only after the destination was confirmed", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { relayPlan, relayStart: { ...running!, sent: 0, filtered: 0 } });
  const capture = await startExample(page);
  await capture.deliver([samples.valid], { streams: { valid: {} } });
  await expect(page.getByTestId("relay-source")).toContainText("192.168.1.77:20000");
  await check(page).click();
  expect((await commands(page, "plan_relay")).map(({ args }) => args)).toEqual([
    {
      sessionId: 7,
      request: {
        sender: "192.168.1.3",
        source: "2.0.0.53",
        destination: "2.0.0.5",
        destinationPort: 20000,
      },
    },
  ]);
  await expect(page.getByTestId("relay-path").locator("dd")).toHaveText([
    "192.168.1.3",
    "192.168.1.77:20000 · en7 · USB LAN",
    "2.0.0.53 · en8 · Thunderbolt LAN",
    "2.0.0.5:20000",
  ]);
  const warnings = page.getByTestId("warnings");
  for (const text of ["agrees", "original bytes", "not whether the destination received", "back"]) {
    await expect(warnings).toContainText(text);
  }
  await expect(relayOn(page)).toHaveCount(0);
  await expectNothingStarted(page);
  await expectNoClippedControls(page);
  await screenshot(page, info, "confirm");

  await page.getByRole("button", { name: "Start relay to 2.0.0.5:20000" }).click();
  expect((await commands(page, "start_relay")).map(({ args }) => args)).toEqual([
    { token: relayPlan.token },
  ]);
  await expect(relayOn(page)).toContainText("RELAY → 2.0.0.5:20000 · sent 0");
  await expect(page.getByText("LOCAL ONLY")).toHaveCount(0);
  await capture.deliver([samples.valid], {
    streams: { valid: {} },
    relay: { ...running!, sendErrors: 2, lastSendError: 65 },
  });
  await expect(page.getByTestId("relay-counters").locator("dd")).toHaveText([
    "120",
    "2 · last OS error 65",
    "4",
    "0",
  ]);
  await expect(page.getByTestId("relay-path")).toContainText("2.0.0.53:50123");
  await expect(panel(page)).toContainText("does not show that the destination received it");
  await expectNoClippedControls(page);
  await screenshot(page, info, "running");

  // Visible from every screen.
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await expect(relayOn(page)).toBeVisible();
  await expectNoClippedControls(page);
  await screenshot(page, info, "capture");
  await openRelay(page);
  await setNative(page, { relayStop: requested! });
  await page.getByRole("button", { name: "Stop relay" }).click();
  expect((await commands(page, "stop_relay")).map(({ args }) => args)).toEqual([{ sessionId: 7 }]);
  await expect(relayOn(page)).toHaveCount(0);
  await expect(panel(page)).toContainText("The relay was stopped.");
  await expect(check(page)).toBeEnabled();
  expect(await commands(page, "stop_capture")).toEqual([]);
});

test("a relay that lost its path says why and does not start again", async ({ page }, info) => {
  await open(page, null, adapters);
  await setNative(page, { relayPlan, relayStart: running! });
  const capture = await startExample(page);
  await capture.deliver([], { relay: running! });
  await expect(relayOn(page)).toBeVisible();
  await capture.deliver([], { relay: lost! });
  await expect(relayOn(page)).toHaveCount(0);
  await expect(panel(page)).toContainText("This Mac does not have 2.0.0.53 now.");
  await expect(panel(page)).toContainText("stays off until you start it again");
  await expectNoClippedControls(page);
  await screenshot(page, info, "lost");
  await page.getByRole("button", { name: "Free-D capture" }).click();
  await expect(page.getByTestId("relay-stopped")).toContainText("2.0.0.53");
  await capture.deliver([samples.valid], { streams: { valid: {} }, relay: lost! });
  await expectNothingStarted(page);
});

test("refusals and unsuitable captures are explained", async ({ page }) => {
  await open(page, null, adapters);
  await setNative(page, { relayPlan: { code: "OWN_ADDRESS", field: "DESTINATION", interface: "en8" } });
  await startExample(page);
  await check(page).click();
  await expect(panel(page).getByRole("alert")).toContainText("could make a loop");
  await setNative(page, { relayPlan });
  await check(page).click();
  await expect(page.getByRole("group", { name: "Confirm the destination" })).toBeVisible();
  // The plan belongs to this capture.
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByRole("group", { name: "Confirm the destination" })).toHaveCount(0);

  await page.getByLabel("Listen address").selectOption("0.0.0.0");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(page.getByTestId("relay-source")).toContainText("receives on every address");
  await expect(check(page)).toBeDisabled();
  await expectNothingStarted(page);
});

test("a port in use names its holder", async ({ page }, info) => {
  const error = { code: "BIND_FAILED", reason: "ADDRESS_IN_USE", osError: 48 } as const;
  await open(page, error, adapters);
  await setNative(page, { portOwners: portOwners.slice(0, 1) });
  await page.getByLabel("UDP port", { exact: true }).fill("20000");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(page.getByTestId("port-owners")).toContainText("Receiver (PID 4711)");
  await expect(page.getByTestId("port-owners")).toContainText("does not share the port");
  await screenshot(page, info, "port-in-use");
  await setNative(page, { portOwners: [] });
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(page.getByTestId("port-owners")).toContainText("macOS does not show which program");
});

test("loading a profile starts neither a capture nor a relay", async ({ page }) => {
  await open(page, null, adapters);
  const profile = {
    name: "Stage",
    nic: null,
    ipv4: null,
    target: "2.0.0.5",
    ports: [20000],
    expectedRate: null,
    cameraId: null,
    aliases: [],
  };
  await setNative(page, { profiles: { profiles: [{ id: 1, profile }], damagedFile: null } });
  await page.getByRole("button", { name: "Network", exact: true }).click();
  await page.getByRole("tab", { name: "Profiles" }).click();
  await page.getByRole("button", { name: /^Stage/ }).click();
  await page.getByRole("button", { name: /^Load/ }).click();
  await expect(page.getByLabel("UDP port", { exact: true })).toHaveValue("20000");
  await openRelay(page);
  await expect(panel(page).getByLabel("Destination device")).toHaveValue("");
  for (const name of ["start_capture", "plan_relay", "start_relay"]) {
    expect(await commands(page, name)).toEqual([]);
  }
});
