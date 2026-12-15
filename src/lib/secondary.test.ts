import { beforeEach, expect, test, vi } from "vitest";
import { adapterId } from "./adapters";
import {
  applySecondary,
  forgetSecondary,
  listNics,
  planSecondary,
  planSecondaryRemoval,
  secondaryState,
} from "./api";
import { initialCapture, useCapture } from "./capture";
import {
  nicInventory,
  secondaryErrors,
  secondaryPlans,
  secondaryReports,
  secondaryStates,
} from "./contracts.samples";
import type {
  SecondaryCommandError,
  SecondaryOverview,
  SecondaryPlan,
  SecondaryReport,
} from "./contracts";
import { secondaryErrorText } from "./errors";
import { initialNetwork, useNetwork } from "./network";
import { initialSecondary, useSecondary } from "./secondary";

vi.mock("./api", () => ({
  applySecondary: vi.fn(),
  forgetSecondary: vi.fn(),
  listNics: vi.fn(),
  planSecondary: vi.fn(),
  planSecondaryRemoval: vi.fn(),
  secondaryState: vi.fn(),
}));

const id = adapterId(nicInventory.adapters[0]!);
const [toAdd, toRemove] = secondaryPlans as SecondaryPlan[];
const report = secondaryReports[0] as SecondaryReport;
const states = secondaryStates as SecondaryOverview[];
const locked = states.find(({ writeVerified }) => !writeVerified)!;
const verified = states.find(({ writeVerified }) => writeVerified)!;
const store = () => useSecondary.getState();

beforeEach(() => {
  vi.resetAllMocks();
  useCapture.setState({ ...initialCapture, nics: nicInventory });
  useNetwork.setState({ ...initialNetwork, selected: id });
  useSecondary.setState({ ...initialSecondary, overview: verified });
  vi.mocked(secondaryState).mockResolvedValue(verified);
  vi.mocked(listNics).mockResolvedValue(nicInventory);
  vi.mocked(planSecondary).mockResolvedValue(toAdd!);
  vi.mocked(planSecondaryRemoval).mockResolvedValue(toRemove!);
});

test("the address is sent as typed, so a missing prefix is not filled in", async () => {
  store().edit({ address: " 2.0.0.53 ", target: " " });
  await store().plan();
  expect(planSecondary).toHaveBeenCalledExactlyOnceWith({
    interface: "en7",
    address: "2.0.0.53",
    target: null,
  });
  expect(applySecondary).not.toHaveBeenCalled();
});

test("an edit or another adapter withdraws the plan, also one on its way", async () => {
  for (const act of [
    () => store().edit({ target: "2.0.0.6" }),
    () => useNetwork.getState().select("another"),
    () => store().discard(),
  ]) {
    useNetwork.setState({ selected: id });
    await store().plan();
    expect(store().pending).not.toBeNull();
    act();
    expect(store().pending).toBeNull();

    useNetwork.setState({ selected: id });
    let answer = (_: SecondaryPlan) => {};
    vi.mocked(planSecondary).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const asked = store().plan();
    act();
    answer(toAdd!);
    await asked;
    expect(store()).toMatchObject({ pending: null, busy: null });
  }
  await store().apply();
  expect(applySecondary).not.toHaveBeenCalled();
});

test("a locked write adds nothing, but a removal is possible", async () => {
  useSecondary.setState({ overview: locked });
  vi.mocked(applySecondary).mockResolvedValue(report);
  await store().plan();
  await store().apply();
  expect(applySecondary).not.toHaveBeenCalled();
  await store().planRemoval();
  await store().apply();
  expect(applySecondary).toHaveBeenCalledExactlyOnceWith(toRemove!.token);
});

test("a confirmed plan runs once and the state is read again", async () => {
  await store().plan();
  vi.mocked(applySecondary).mockResolvedValueOnce(report);
  await Promise.all([store().apply(), store().apply()]);
  expect(applySecondary).toHaveBeenCalledTimes(1);
  expect(store()).toMatchObject({ pending: null, busy: null, result: { report } });
  expect(secondaryState).toHaveBeenCalledTimes(1);
  expect(listNics).toHaveBeenCalledTimes(1);
});

test("a refusal shows the reason and no result", async () => {
  await store().plan();
  const error = { code: "RELAY_RUNNING" };
  vi.mocked(applySecondary).mockRejectedValueOnce(error);
  await store().apply();
  expect(store()).toMatchObject({ error, result: null, pending: null, busy: null });
});

test("nothing else starts while a step runs", async () => {
  await store().plan();
  let finish = (_: SecondaryReport) => {};
  vi.mocked(applySecondary).mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
  const applied = store().apply();
  await store().plan();
  await store().planRemoval();
  await store().forget();
  expect(store().busy).toBe("APPLYING");
  expect(planSecondary).toHaveBeenCalledTimes(1);
  expect(planSecondaryRemoval).not.toHaveBeenCalled();
  expect(forgetSecondary).not.toHaveBeenCalled();
  finish(report);
  await applied;
  expect(store().result?.report).toEqual(report);
});

test("every refusal has a complete sentence", () => {
  for (const error of secondaryErrors as SecondaryCommandError[]) {
    expect(secondaryErrorText(error)).toMatch(/^[A-Z{][^{}]*\.$/i);
  }
});
