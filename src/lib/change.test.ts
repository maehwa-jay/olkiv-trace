import { beforeEach, expect, test, vi } from "vitest";
import { adapterId } from "./adapters";
import { applyChange, changeState, dismissRecovery, listNics, planChange, planRecovery } from "./api";
import { initialCapture, useCapture } from "./capture";
import { initialChange, useChange } from "./change";
import {
  changeErrors,
  changeFailures,
  changePlans,
  changeReports,
  changeStates,
  nicInventory,
} from "./contracts.samples";
import type { ChangeCommandError, ChangePlan, ChangeReport, ChangeState } from "./contracts";
import { changeErrorText, failureText } from "./errors";
import { initialNetwork, useNetwork } from "./network";

vi.mock("./api", () => ({
  applyChange: vi.fn(),
  changeState: vi.fn(),
  dismissRecovery: vi.fn(),
  listNics: vi.fn(),
  planChange: vi.fn(),
  planRecovery: vi.fn(),
}));

const id = adapterId(nicInventory.adapters[0]!);
const plans = changePlans as ChangePlan[];
const routed = plans.find((plan) => plan.defaultRoute !== null)!;
const plain = plans.find((plan) => plan.defaultRoute === null)!;
const report = changeReports[0] as ChangeReport;
const state = changeStates[0] as ChangeState;
const change = () => useChange.getState();

beforeEach(() => {
  vi.resetAllMocks();
  useCapture.setState({ ...initialCapture, nics: nicInventory });
  useNetwork.setState({ ...initialNetwork, selected: id });
  useChange.setState(initialChange);
  vi.mocked(changeState).mockResolvedValue(state);
  vi.mocked(listNics).mockResolvedValue(nicInventory);
});

async function plan(answer: ChangePlan) {
  vi.mocked(planChange).mockResolvedValueOnce(answer);
  await change().plan();
}

test("a check sends the typed settings and changes nothing", async () => {
  change().edit({ address: " 10.20.0.5/16 ", router: " " });
  await plan(plain);
  expect(planChange).toHaveBeenCalledExactlyOnceWith({
    interface: "en7",
    settings: { method: "STATIC", address: "10.20.0.5/16", router: null },
  });
  change().edit({ method: "DHCP" });
  await plan(plain);
  expect(planChange).toHaveBeenLastCalledWith({ interface: "en7", settings: { method: "DHCP" } });
  expect(applyChange).not.toHaveBeenCalled();
});

test("an edit or another adapter withdraws the plan, also one on its way", async () => {
  for (const act of [
    () => change().edit({ address: "10.0.0.6/24" }),
    () => useNetwork.getState().select("another"),
    () => change().discard(),
  ]) {
    useNetwork.setState({ selected: id });
    await plan(plain);
    expect(change().pending).not.toBeNull();
    act();
    expect(change().pending).toBeNull();

    useNetwork.setState({ selected: id });
    let answer = (_: ChangePlan) => {};
    vi.mocked(planChange).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const asked = change().plan();
    act();
    answer(plain);
    await asked;
    expect(change()).toMatchObject({ pending: null, busy: null });
  }
  await change().apply();
  expect(applyChange).not.toHaveBeenCalled();
});

test("typed settings do not move to another adapter", () => {
  change().edit({ address: "10.0.0.6/24" });
  useNetwork.getState().select("another");
  expect(change().draft).toEqual(initialChange.draft);
});

test("an effect on the default route needs its own approval for each plan", async () => {
  await plan(routed);
  await change().apply();
  expect(applyChange).not.toHaveBeenCalled();
  change().approveRoute(true);
  await plan(routed);
  expect(change().routeApproved).toBe(false);
  change().approveRoute(true);
  vi.mocked(applyChange).mockResolvedValueOnce(report);
  await Promise.all([change().apply(), change().apply()]);
  expect(applyChange).toHaveBeenCalledExactlyOnceWith(routed.token, true);
  expect(change()).toMatchObject({ pending: null, busy: null, result: { report } });
  expect(listNics).toHaveBeenCalledTimes(1);
  expect(change().state).toEqual(state);
});

test("a refused change shows the reason and no result", async () => {
  await plan(plain);
  const error = { code: "STALE_PLAN" };
  vi.mocked(applyChange).mockRejectedValueOnce(error);
  await change().apply();
  expect(change()).toMatchObject({ error, result: null, pending: null, busy: null });
});

test("nothing else starts while a change runs", async () => {
  await plan(plain);
  let finish = (_: ChangeReport) => {};
  vi.mocked(applyChange).mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
  const applied = change().apply();
  await change().plan();
  await change().planRecovery();
  await change().dismissRecovery();
  useNetwork.getState().select("another");
  expect(change().busy).toBe("APPLYING");
  expect(planChange).toHaveBeenCalledTimes(1);
  expect(planRecovery).not.toHaveBeenCalled();
  expect(dismissRecovery).not.toHaveBeenCalled();
  finish(report);
  await applied;
  expect(change().result?.report).toEqual(report);
});

test("an absent adapter is refused without asking Rust", async () => {
  const absent = { ...nicInventory.adapters[0]!, present: false };
  for (const adapters of [[absent], []]) {
    useCapture.setState({ nics: { adapters } });
    await change().plan();
    expect(change().error).toEqual({ code: "ADAPTER_NOT_FOUND" });
  }
  expect(planChange).not.toHaveBeenCalled();
});

test("every refusal and failure has a complete sentence", () => {
  for (const error of changeErrors as ChangeCommandError[]) {
    expect(changeErrorText(error)).toMatch(/^[A-Z{][^{}]*\.$/i);
  }
  for (const failure of changeFailures) {
    expect(failureText(failure)).toMatch(/^[A-Za-z][^{}]*\.$/);
  }
});
