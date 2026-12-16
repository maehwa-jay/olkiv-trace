import { create } from "zustand";
import { lookupRoute, readNeighbors, readRoutes } from "./api";
import type { RouteCommandError } from "./api";
import type { Neighbor, RouteAnswer, RouteEntry } from "./contracts";

/** One table as macOS had it at `readAt`, on the clock of `Date.now()`. */
export type Reading<T> =
  | { rows: T[]; readAt: number; error: null }
  /** A table that cannot be read is not an empty one, and an old one is not shown. */
  | { rows: null; readAt: number; error: RouteCommandError };

interface RouteStore {
  routes: Reading<RouteEntry> | null;
  neighbors: Reading<Neighbor> | null;
  reading: boolean;
  target: string;
  answer: { value: RouteAnswer; readAt: number } | null;
  lookupError: RouteCommandError | null;

  /** Reads both tables. They are never read on their own, so `readAt` is always shown. */
  refresh(): Promise<void>;
  edit(target: string): void;
  lookup(): Promise<void>;
}

export const initialRoutes = {
  routes: null,
  neighbors: null,
  reading: false,
  target: "",
  answer: null,
  lookupError: null,
} satisfies Partial<RouteStore>;

const settle = <T>(rows: Promise<T[]>): Promise<Reading<T>> =>
  rows.then(
    (rows) => ({ rows, readAt: Date.now(), error: null }),
    (error: RouteCommandError) => ({ rows: null, readAt: Date.now(), error }),
  );

export const isDefaultRoute = ({ destination, prefix }: RouteEntry): boolean =>
  destination === "0.0.0.0" && prefix === 0;

export const useRoutes = create<RouteStore>()((set, get) => {
  /** An answer counts only for the latest question. */
  let question = 0;

  return {
    ...initialRoutes,

    async refresh() {
      if (get().reading) return;
      set({ reading: true });
      const [routes, neighbors] = await Promise.all([
        settle(readRoutes()),
        settle(readNeighbors()),
      ]);
      set({ routes, neighbors, reading: false });
    },

    edit(target) {
      question += 1;
      set({ target, answer: null, lookupError: null });
    },

    async lookup() {
      const id = ++question;
      set({ answer: null, lookupError: null });
      try {
        const value = await lookupRoute(get().target);
        if (id === question) set({ answer: { value, readAt: Date.now() } });
      } catch (error) {
        if (id === question) set({ lookupError: error as RouteCommandError });
      }
    },
  };
});
