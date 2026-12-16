import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import {
  pingOffer,
  pingReports,
  scanReports,
  tcpOffer,
  tcpReports,
} from "../src/lib/contracts.samples";
import type {
  PingReport,
  PingSample,
  PortStatus,
  ScanReport,
  TcpReport,
} from "../src/lib/contracts";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };
import { expectNoClippedControls, failOnErrors, screenshot } from "./checks";
import { commands, open, setNative } from "./native";

// All values here are invented, and the native side is a fake. The engine is tested in Rust.

const texts = { en, ko };
type Language = keyof typeof texts;

const [, cancelled, notDirect] = pingReports as PingReport[];
const [, tcpEnded] = tcpReports as TcpReport[];

/** 90 requests: one time span without replies and one that macOS could not send. */
const samples = Array.from({ length: 90 }, (_, index): PingSample => {
  const time = { atMs: index * 1000, unixMicros: 1_797_348_170_000_000 + index * 1_000_000 };
  if (index >= 40 && index < 46) return { ...time, status: "NO_REPLY" };
  if (index === 70) return { ...time, status: "SEND_FAILED", osError: 64 };
  return { ...time, status: "REPLIED", rttMs: 0.6 + ((index * 7) % 10) / 20 };
});
const running: PingReport = {
  ...cancelled!,
  state: "RUNNING",
  sent: 89,
  replied: 83,
  rtt: { minMs: 0.6, avgMs: 0.82, maxMs: 1.05 },
  samples,
};

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const approval = (page: Page, text = en) =>
  page.getByRole("group", { name: text["approval.title"] });
const value = (page: Page, name: string) => page.locator(`[data-value="${name}"] dd`);

async function openReach(page: Page, language: Language = "en") {
  await open(page);
  await setNative(page, { pingOffer, tcpOffer, ping: running, tcp: tcpEnded! });
  if (language === "ko") await page.locator('select:has(option[value="ko"])').selectOption("ko");
  const text = texts[language];
  await button(page, text["nav.network"]).click();
  await page.getByRole("tab", { name: text["reach.title"] }).click();
  await page.locator('tr[data-adapter="en7"]').click();
  await page.getByLabel(text["reach.target"]).fill("2.0.0.5");
  return text;
}

async function checkPorts(page: Page, ports: string, text = en) {
  await page.getByLabel(text["reach.ports"]).fill(ports);
  await button(page, text["reach.checkTcp"]).click();
}

test.beforeEach(({ page }) => failOnErrors(page));

for (const language of ["en", "ko"] as const) {
  test(`a continuous ping shows its statistics until it is stopped (${language})`, async ({ page }, info) => {
    const text = await openReach(page, language);
    await expect(page.getByText(text["reach.idle"])).toBeVisible();
    await button(page, text["reach.checkPing"]).click();
    await expect(page.getByTestId("approval-target")).toContainText("2.0.0.5");
    await expect(approval(page, text)).toContainText(text["reach.pingNote"]);
    expect(await commands(page, "start_scan")).toEqual([]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `ping-approval-${language}`);

    const approve = text["reach.approvePing"].replace("{address}", "2.0.0.5");
    await button(page, approve).click();
    await expect(value(page, "sent")).toHaveText("89");
    await expect(value(page, "replied")).toHaveText("83");
    await expect(value(page, "noReply")).toHaveText("6");
    await expect(value(page, "notSent")).toHaveText("1");
    await expect(value(page, "min")).toHaveText("≤ 0.60 ms");
    await expect(value(page, "avg")).toHaveText("≤ 0.82 ms");
    await expect(value(page, "max")).toHaveText("≤ 1.05 ms");
    const chart = page.getByRole("img", { name: text["ping.chart"] });
    // No value is drawn where none was measured.
    await expect(chart.locator("polyline")).toHaveCount(3);
    await expect(chart.locator(".no-reply")).toHaveCount(6);
    await expect(chart.locator(".not-sent")).toHaveCount(1);
    await expect(page.locator(".reach")).toContainText(text["ping.note"]);
    await expect(button(page, text["reach.checkTcp"])).toBeDisabled();
    await expectNoClippedControls(page);
    await screenshot(page, info, `ping-running-${language}`);

    await button(page, text["reach.stopPing"]).click();
    await expect(page.getByTestId("reach-state")).toHaveText(text["scan.CANCELLED"]);
    await expect(button(page, text["reach.stopPing"])).toHaveCount(0);
    const polls = (await commands(page, "ping_report")).length;
    await page.waitForTimeout(1200);
    expect((await commands(page, "ping_report")).length).toBe(polls);
  });

  test(`each result of a port check is told apart (${language})`, async ({ page }, info) => {
    const text = await openReach(page, language);
    await checkPorts(page, "80, 22, 8080, 3000, 5000, 6000", text);
    await expect(approval(page, text)).toContainText("80, 22, 8080, 3000, 5000, 6000");
    await expect(approval(page, text)).toContainText(text["reach.tcpWarning"]);
    expect(await commands(page, "start_scan")).toEqual([]);
    await expectNoClippedControls(page);
    await screenshot(page, info, `tcp-approval-${language}`);

    await button(page, text["reach.approveTcp"].replace("{count}", "6")).click();
    const expected: [number, PortStatus["status"]][] = [
      [80, "OPEN"],
      [22, "REFUSED"],
      [8080, "TIMED_OUT"],
      [3000, "UNREACHABLE"],
      [5000, "FAILED"],
      [6000, "NOT_CHECKED"],
    ];
    for (const [port, status] of expected) {
      const tag = page.locator(`tr[data-port="${port}"] .cell-tag`);
      await expect(tag).toHaveText(text[`portStatus.${status}`]);
    }
    expect(new Set(expected.map(([, status]) => text[`portStatus.${status}`])).size).toBe(6);
    await expect(page.locator('tr[data-port="3000"]')).toContainText("65");
    await expect(page.locator(".reach")).toContainText(text["tcp.note"]);
    await expectNoClippedControls(page);
    await page.getByText(text["tcp.note"]).scrollIntoViewIfNeeded();
    await screenshot(page, info, `tcp-results-${language}`);
  });
}

test("exactly the typed device and ports are asked for, and the token starts them", async ({ page }) => {
  await openReach(page);
  await checkPorts(page, "80 22");
  await button(page, "Approve and check (6)").click();
  await expect(page.locator('tr[data-port="80"]')).toBeVisible();
  const args = async (name: string) => (await commands(page, name)).map(({ args }) => args);
  expect(await args("offer_tcp_check")).toEqual([
    { request: { interface: "en7", address: "2.0.0.5", ports: [80, 22] } },
  ]);
  expect(await args("start_scan")).toEqual([{ token: tcpOffer.token }]);
  expect(await args("offer_ping")).toEqual([]);
});

test("nothing starts without an approval", async ({ page }) => {
  await openReach(page);
  const target = page.getByLabel("One device");
  const withdraw = [
    () => target.fill("2.0.0.6"),
    () => button(page, "Discard").click(),
    () => page.getByLabel("TCP ports, up to 8").fill("81"),
  ];
  for (const change of withdraw) {
    await target.fill("2.0.0.5");
    await target.press("Enter");
    await expect(approval(page)).toBeVisible();
    await change();
    await expect(approval(page)).toHaveCount(0);
  }
  await checkPorts(page, "80, http");
  await expect(page.getByRole("alert")).toContainText("“http” is not a TCP port");
  await setNative(page, {
    tcpOffer: { code: "INVALID_PORTS", reason: { code: "TOO_MANY_PORTS", limit: 8 } },
    pingOffer: { code: "INVALID_TARGETS", reason: { code: "OFF_LINK" } },
  });
  await checkPorts(page, "1 2 3 4 5 6 7 8 9");
  await expect(page.getByRole("alert")).toContainText("at most 8 TCP ports");
  await button(page, "Check continuous ping").click();
  await expect(page.getByRole("alert")).toContainText("not all in one subnet");
  expect(await commands(page, "start_scan")).toEqual([]);
});

test("a refused start and an early end are explained", async ({ page }) => {
  await openReach(page);
  await setNative(page, { scanStartError: { code: "APPROVAL_EXPIRED" } });
  await button(page, "Check continuous ping").click();
  await button(page, "Approve and ping 2.0.0.5").click();
  await expect(page.getByRole("alert")).toContainText("nothing was sent");
  await expect(page.getByTestId("reach-state")).toHaveCount(0);

  await setNative(page, { scanStartError: null, ping: notDirect! });
  await button(page, "Check continuous ping").click();
  await button(page, "Approve and ping 2.0.0.5").click();
  await expect(page.getByTestId("reach-state")).toHaveText("STOPPED EARLY");
  await expect(page.locator(".reach")).toContainText("would not reach 2.0.0.5 directly");
  await expect(value(page, "min")).toHaveText("—");
  await expect(page.locator(".reach")).toContainText("No answer yet");
});

test("a running device search blocks both checks", async ({ page }) => {
  await openReach(page);
  await setNative(page, {
    report: scanReports[0] as ScanReport,
    offer: {
      token: "1",
      interface: "en7",
      addresses: ["2.0.0.5"],
      excluded: [],
      expiresInSeconds: 60,
    },
  });
  await page.getByRole("tab", { name: "Device search" }).click();
  await button(page, "Check ping").click();
  await button(page, "Approve and ping 2.0.0.5").click();
  await page.getByRole("tab", { name: "Ping & TCP" }).click();
  await expect(button(page, "Check continuous ping")).toBeDisabled();
  await expect(button(page, "Check ports")).toBeDisabled();
});

test("no text calls silence a loss or a fault, or an open port a working service", () => {
  for (const text of [en, ko]) {
    expect(text["portStatus.OPEN"]).not.toMatch(/ok|working|정상/i);
    for (const key of ["ping.noReply", "ping.replied", "portStatus.TIMED_OUT"] as const) {
      expect(text[key]).not.toMatch(/loss|lost|off|손실|꺼/i);
    }
  }
});
