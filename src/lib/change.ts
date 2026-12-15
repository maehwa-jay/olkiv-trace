import { create } from "zustand";
import { applyChange, changeState, dismissRecovery, planChange, planRecovery } from "./api";
import type { AdapterChangeError } from "./api";
import { useCapture } from "./capture";
import type { ChangePlan, ChangeReport, ChangeState } from "./contracts";
import { findById, useNetwork } from "./network";

/** The wanted settings as typed. */
export interface ChangeDraft {
  method: "STATIC" | "DHCP";
  address: string;
  router: string;
}

export interface PendingPlan {
  plan: ChangePlan;
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
}

interface ChangeStore {
  draft: ChangeDraft;
  /** Waits for the confirmation of the user. */
  pending: PendingPlan | null;
  routeApproved: boolean;
  busy: "PLANNING" | "APPLYING" | "DISMISSING" | null;
  result: { plan: ChangePlan; report: ChangeReport } | null;
  state: ChangeState | null;
  error: AdapterChangeError | null;

  /** Looks for a change that did not end cleanly. Reads only. */
  refresh(): Promise<void>;
  edit(change: Partial<ChangeDraft>): void;
  /** Shows what would change. Writes nothing. */
  plan(): Promise<void>;
  planRecovery(): Promise<void>;
  approveRoute(approved: boolean): void;
  /** The only function that changes settings of this Mac. */
  apply(): Promise<void>;
  /** Withdraws the plan, or closes the result. */
  discard(): void;
  dismissRecovery(): Promise<void>;
}

export const initialChange = {
  draft: { method: "STATIC", address: "", router: "" },
  pending: null,
  routeApproved: false,
  busy: null,
  result: null,
  state: null,
  error: null,
} satisfies Partial<ChangeStore>;

export const useChange = create<ChangeStore>()((set, get) => {
  /** A plan counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    return {
      pending: null,
      routeApproved: false,
      error: null,
      busy: busy === "PLANNING" ? null : busy,
    };
  };

  const ask = async (plan: () => Promise<ChangePlan>) => {
    if (get().busy) return;
    set({ ...withdraw(), busy: "PLANNING", result: null });
    const id = request;
    try {
      const answer = await plan();
      if (id !== request) return;
      const expiresAt = Date.now() + answer.expiresInSeconds * 1000;
      set({ pending: { plan: answer, expiresAt }, busy: null });
    } catch (error) {
      if (id === request) set({ error: error as AdapterChangeError, busy: null });
    }
  };

  return {
    ...initialChange,

    async refresh() {
      if (get().busy) return;
      try {
        set({ state: await changeState() });
      } catch (error) {
        set({ error: error as AdapterChangeError });
      }
    },

    edit(change) {
      set({ ...withdraw(), draft: { ...get().draft, ...change } });
    },

    async plan() {
      const { method, address, router } = get().draft;
      const { selected } = useNetwork.getState();
      const adapter = findById(useCapture.getState().nics?.adapters, selected);
      if (!adapter?.present || !adapter.bsdName) {
        set({ ...withdraw(), error: { code: "ADAPTER_NOT_FOUND" } });
        return;
      }
      const settings =
        method === "DHCP"
          ? { method }
          : { method, address: address.trim(), router: router.trim() || null };
      const name = adapter.bsdName;
      await ask(() => planChange({ interface: name, settings }));
    },

    planRecovery: () => ask(planRecovery),

    approveRoute(routeApproved) {
      set({ routeApproved });
    },

    async apply() {
      // Only one step at a time has a plan, so this cannot run twice.
      const { pending, routeApproved } = get();
      if (!pending) return;
      const { plan } = pending;
      if (plan.defaultRoute && !routeApproved) return;
      set({ ...withdraw(), busy: "APPLYING" });
      try {
        const report = await applyChange(plan.token, routeApproved);
        set({ result: { plan, report }, busy: null });
      } catch (error) {
        set({ error: error as AdapterChangeError, busy: null });
      }
      await Promise.all([get().refresh(), useCapture.getState().refreshNics()]);
    },

    discard() {
      set({ ...withdraw(), result: null });
    },

    async dismissRecovery() {
      if (get().busy) return;
      set({ ...withdraw(), busy: "DISMISSING" });
      try {
        await dismissRecovery();
      } catch (error) {
        set({ error: error as AdapterChangeError });
      }
      set({ busy: null });
      await get().refresh();
    },
  };
});

// A plan and the typed settings belong to one adapter.
useNetwork.subscribe(({ selected }, before) => {
  if (selected === before.selected) return;
  useChange.getState().discard();
  useChange.setState({ draft: initialChange.draft });
});
