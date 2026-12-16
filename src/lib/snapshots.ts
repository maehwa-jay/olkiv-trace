import { create } from "zustand";
import {
  compareSnapshots,
  deleteSnapshot,
  listSnapshots,
  saveComparison,
  takeSnapshot,
} from "./api";
import type { SnapshotCommandError } from "./api";
import type { ComparisonReport, DifferenceKind, SnapshotList } from "./contracts";
import { recordingName } from "./recordings";

interface SnapshotStore {
  list: SnapshotList | null;
  name: string;
  /** IDs of the snapshots to compare. `after` is this Mac as it is now when it is `null`. */
  before: number | null;
  after: number | null;
  busy: boolean;
  report: ComparisonReport | null;
  /** The last file that was saved. */
  saved: string | null;
  error: SnapshotCommandError | null;

  refresh(): Promise<void>;
  rename(name: string): void;
  /** Reads the settings of this Mac and saves them under the name. Changes nothing. */
  take(): Promise<void>;
  remove(id: number): Promise<void>;
  choose(change: Partial<Pick<SnapshotStore, "before" | "after">>): void;
  compare(): Promise<void>;
  /** Writes the comparison on the screen to a new file. */
  save(): Promise<void>;
}

export const initialSnapshots = {
  list: null,
  name: "",
  before: null,
  after: null,
  busy: false,
  report: null,
  saved: null,
  error: null,
} satisfies Partial<SnapshotStore>;

/** How many items of a comparison are of each kind. An adapter counts as one. */
export function kindCounts({ comparison }: ComparisonReport): Record<DifferenceKind, number> {
  const counts = { ADDED: 0, REMOVED: 0, CHANGED: 0, UNKNOWN: 0, SAME: 0 };
  const { adapters, dns, routes } = comparison;
  for (const { kind } of [...adapters, dns, ...routes]) counts[kind] += 1;
  return counts;
}

export const useSnapshots = create<SnapshotStore>()((set, get) => {
  /** Runs one step at a time and keeps its error. */
  const step = async (work: () => Promise<Partial<SnapshotStore>>) => {
    if (get().busy) return;
    set({ busy: true, error: null, saved: null });
    try {
      set(await work());
    } catch (error) {
      set({ error: error as SnapshotCommandError });
    }
    set({ busy: false });
  };

  /** Reads the list, and drops a choice that is no longer in it. */
  const read = async () => {
    const list = await listSnapshots();
    const { before, after } = get();
    const kept = (id: number | null) => list.snapshots.some((entry) => entry.id === id);
    return {
      list,
      before: kept(before) ? before : (list.snapshots.at(-1)?.id ?? null),
      after: kept(after) ? after : null,
    };
  };

  return {
    ...initialSnapshots,

    refresh: () => step(read),

    rename(name) {
      set({ name, error: null });
    },

    take: () =>
      step(async () => {
        await takeSnapshot(get().name);
        // It is saved now, also when the list cannot be read.
        set({ name: "" });
        return read();
      }),

    remove: (id) =>
      step(async () => {
        await deleteSnapshot(id);
        return read();
      }),

    choose(change) {
      // The result would pass for one of the new choice.
      set({ ...change, report: null, saved: null, error: null });
    },

    compare: () =>
      step(async () => {
        const { before, after } = get();
        set({ report: null });
        return before === null ? {} : { report: await compareSnapshots(before, after) };
      }),

    save: () =>
      step(async () => {
        const { report } = get();
        if (!report) return {};
        return { saved: await saveComparison(report.id, recordingName("comparison", new Date())) };
      }),
  };
});
