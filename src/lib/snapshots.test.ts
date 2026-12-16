import { beforeEach, expect, test, vi } from "vitest";
import {
  compareSnapshots,
  deleteSnapshot,
  listSnapshots,
  saveComparison,
  takeSnapshot,
} from "./api";
import { comparisonReports, snapshotErrors, snapshotList } from "./contracts.samples";
import type { ComparisonReport, SnapshotError, SnapshotList } from "./contracts";
import { snapshotErrorText } from "./errors";
import { useLocale } from "./i18n";
import { initialSnapshots, kindCounts, useSnapshots } from "./snapshots";

vi.mock("./api", () => ({
  compareSnapshots: vi.fn(),
  deleteSnapshot: vi.fn(),
  listSnapshots: vi.fn(),
  saveComparison: vi.fn(),
  takeSnapshot: vi.fn(),
}));

const store = () => useSnapshots.getState();
const list: SnapshotList = snapshotList;
const reports = comparisonReports as ComparisonReport[];

beforeEach(() => {
  vi.resetAllMocks();
  useSnapshots.setState(initialSnapshots);
  vi.mocked(listSnapshots).mockResolvedValue(list);
});

test("the newest snapshot is compared with this Mac unless the user chooses", async () => {
  await store().refresh();
  expect(store()).toMatchObject({ list, before: 2, after: null, busy: false });
  vi.mocked(compareSnapshots).mockResolvedValue(reports[0]!);
  await store().compare();
  expect(compareSnapshots).toHaveBeenLastCalledWith(2, null);
  expect(store().report).toEqual(reports[0]);

  // A result never stands under another choice.
  store().choose({ before: 1, after: 2 });
  expect(store().report).toBeNull();
  await store().compare();
  expect(compareSnapshots).toHaveBeenLastCalledWith(1, 2);
  // Reading the list again keeps the choice.
  await store().refresh();
  expect(store()).toMatchObject({ before: 1, after: 2 });
});

test("a failed comparison leaves no old result", async () => {
  useSnapshots.setState({ list, before: 1, report: reports[0]! });
  vi.mocked(compareSnapshots).mockRejectedValueOnce(snapshotErrors[0]);
  await store().compare();
  expect(store()).toMatchObject({ report: null, error: snapshotErrors[0], busy: false });
});

test("a refused snapshot keeps its name, and a taken one clears it", async () => {
  store().rename("Before the show");
  vi.mocked(takeSnapshot).mockRejectedValueOnce(snapshotErrors[4]);
  await store().take();
  expect(store()).toMatchObject({ name: "Before the show", error: snapshotErrors[4] });
  vi.mocked(takeSnapshot).mockResolvedValueOnce(list.snapshots[1]!);
  await Promise.all([store().take(), store().take()]);
  expect(takeSnapshot).toHaveBeenCalledTimes(2);
  expect(takeSnapshot).toHaveBeenLastCalledWith("Before the show");
  expect(store()).toMatchObject({ name: "", error: null, list });
});

test("a deleted snapshot is no longer chosen", async () => {
  useSnapshots.setState({ list, before: 2, after: 2 });
  vi.mocked(deleteSnapshot).mockResolvedValueOnce(null);
  vi.mocked(listSnapshots).mockResolvedValueOnce({ ...list, snapshots: [list.snapshots[0]!] });
  await store().remove(2);
  expect(deleteSnapshot).toHaveBeenCalledWith(2);
  expect(store()).toMatchObject({ before: 1, after: null });
});

test("only the comparison on the screen is saved", async () => {
  await store().save();
  expect(saveComparison).not.toHaveBeenCalled();
  useSnapshots.setState({ report: reports[1]! });
  vi.mocked(saveComparison).mockResolvedValueOnce("comparison.json");
  await store().save();
  const [id, name] = vi.mocked(saveComparison).mock.lastCall!;
  expect(id).toBe(reports[1]!.id);
  expect(name).toMatch(/^comparison_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d$/);
  expect(store().saved).toBe("comparison.json");
});

test("every item of a comparison is counted once, and unknown is not the same", () => {
  expect(kindCounts(reports[0]!)).toEqual({ ADDED: 1, REMOVED: 2, CHANGED: 4, UNKNOWN: 2, SAME: 1 });
  // Both sides are equal here, but what no side reported stays unknown.
  expect(kindCounts(reports[1]!)).toEqual({ ADDED: 0, REMOVED: 0, CHANGED: 0, UNKNOWN: 3, SAME: 6 });
  expect(reports[2]!.comparison.dns.kind).toBe("UNKNOWN");
});

test("every refusal has a text in both languages", () => {
  for (const locale of ["en", "ko"] as const) {
    useLocale.setState({ locale });
    for (const error of snapshotErrors as SnapshotError[]) {
      expect(snapshotErrorText(error)).toMatch(/^[^{}]+[.]$/);
    }
  }
  useLocale.setState({ locale: "en" });
});
