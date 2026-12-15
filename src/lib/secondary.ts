import { create } from "zustand";
import {
  applySecondary,
  forgetSecondary,
  planSecondary,
  planSecondaryRemoval,
  secondaryState,
} from "./api";
import type { SecondaryAddressError } from "./api";
import { useCapture } from "./capture";
import type { Ownership, SecondaryOverview, SecondaryPlan, SecondaryReport } from "./contracts";
import { findById, useNetwork } from "./network";

/** As typed. A missing prefix is refused by Rust, never filled in here. */
export interface SecondaryDraft {
  address: string;
  target: string;
}

export interface PendingSecondary {
  plan: SecondaryPlan;
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
}

interface SecondaryStore {
  draft: SecondaryDraft;
  /** Waits for the confirmation of the user. */
  pending: PendingSecondary | null;
  busy: "PLANNING" | "APPLYING" | "FORGETTING" | null;
  result: { plan: SecondaryPlan; report: SecondaryReport } | null;
  overview: SecondaryOverview | null;
  error: SecondaryAddressError | null;

  /** Compares the address on record with this Mac. Reads only. */
  refresh(): Promise<void>;
  edit(change: Partial<SecondaryDraft>): void;
  /** Shows what would change. Writes nothing. */
  plan(): Promise<void>;
  planRemoval(): Promise<void>;
  /** The only function that adds or removes the address. */
  apply(): Promise<void>;
  /** Withdraws the plan, or closes the result. */
  discard(): void;
  forget(): Promise<void>;
}

export const initialSecondary = {
  draft: { address: "", target: "" },
  pending: null,
  busy: null,
  result: null,
  overview: null,
  error: null,
} satisfies Partial<SecondaryStore>;

/** Whether the service on this Mac certainly is the one that TRACE made. */
export const isOwned = (ownership: Ownership | null): boolean =>
  ownership === "IN_USE" || ownership === "NOT_IN_USE";

export const useSecondary = create<SecondaryStore>()((set, get) => {
  /** A plan counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    return { pending: null, error: null, busy: busy === "PLANNING" ? null : busy };
  };

  const ask = async (plan: () => Promise<SecondaryPlan>) => {
    if (get().busy) return;
    set({ ...withdraw(), busy: "PLANNING", result: null });
    const id = request;
    try {
      const answer = await plan();
      if (id !== request) return;
      const expiresAt = Date.now() + answer.expiresInSeconds * 1000;
      set({ pending: { plan: answer, expiresAt }, busy: null });
    } catch (error) {
      if (id === request) set({ error: error as SecondaryAddressError, busy: null });
    }
  };

  return {
    ...initialSecondary,

    async refresh() {
      if (get().busy) return;
      try {
        set({ overview: await secondaryState() });
      } catch (error) {
        set({ error: error as SecondaryAddressError });
      }
    },

    edit(change) {
      set({ ...withdraw(), draft: { ...get().draft, ...change } });
    },

    async plan() {
      const { address, target } = get().draft;
      const { selected } = useNetwork.getState();
      const adapter = findById(useCapture.getState().nics?.adapters, selected);
      if (!adapter?.present || !adapter.bsdName) {
        set({ ...withdraw(), error: { code: "ADAPTER_NOT_FOUND" } });
        return;
      }
      const name = adapter.bsdName;
      await ask(() =>
        planSecondary({ interface: name, address: address.trim(), target: target.trim() || null }),
      );
    },

    planRemoval: () => ask(planSecondaryRemoval),

    async apply() {
      const { pending, overview } = get();
      if (!pending) return;
      const { plan } = pending;
      if (plan.kind === "ADD" && !overview?.writeVerified) return;
      set({ ...withdraw(), busy: "APPLYING" });
      try {
        const report = await applySecondary(plan.token);
        set({ result: { plan, report }, busy: null });
      } catch (error) {
        set({ error: error as SecondaryAddressError, busy: null });
      }
      await Promise.all([get().refresh(), useCapture.getState().refreshNics()]);
    },

    discard() {
      set({ ...withdraw(), result: null });
    },

    async forget() {
      if (get().busy) return;
      set({ ...withdraw(), busy: "FORGETTING" });
      try {
        await forgetSecondary();
      } catch (error) {
        set({ error: error as SecondaryAddressError });
      }
      set({ busy: null });
      await get().refresh();
    },
  };
});

// A plan and the typed address belong to one adapter.
useNetwork.subscribe(({ selected }, before) => {
  if (selected === before.selected) return;
  useSecondary.getState().discard();
  useSecondary.setState({ draft: initialSecondary.draft });
});
