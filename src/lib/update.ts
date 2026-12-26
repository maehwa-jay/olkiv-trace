import { create } from "zustand";
import { checkUpdate, installUpdate, restartApp, saveUpdateSettings, updateSettings } from "./api";
import type { UpdateCommandError } from "./api";
import type { UpdateCheck, UpdateProgress, UpdateSettings } from "./contracts";

/** After the window has settled, so the first check never slows the start. */
export const FIRST_CHECK_MS = 5_000;
export const CHECK_EVERY_MS = 24 * 60 * 60 * 1000;

type Available = Extract<UpdateCheck, { state: "AVAILABLE" }>;

export type UpdatePhase =
  | { phase: "IDLE" }
  | { phase: "CHECKING" }
  | { phase: "CURRENT"; current: string }
  | { phase: "AVAILABLE"; update: Available }
  | { phase: "DOWNLOADING"; update: Available; progress: UpdateProgress | null }
  /** Installed. It runs after a restart. */
  | { phase: "INSTALLED"; version: string };

interface UpdateStore {
  /** `null` until read. */
  settings: UpdateSettings | null;
  state: UpdatePhase;
  /** Of the last step the user started. Automatic checks fail quietly. */
  error: UpdateCommandError | null;
  /** The version whose notice the user put off until the next start. */
  postponed: string | null;
  panelOpen: boolean;
  load(): Promise<void>;
  save(change: Partial<UpdateSettings>): Promise<void>;
  /** `quiet` for the automatic checks: a failure is kept off the screen. */
  check(quiet?: boolean): Promise<void>;
  install(): Promise<void>;
  restart(): Promise<void>;
  postpone(): void;
  setPanel(open: boolean): void;
}

const failed = (error: unknown): UpdateCommandError =>
  typeof error === "object" && error !== null && "code" in error
    ? (error as UpdateCommandError)
    : { code: "IPC_FAILED", detail: String(error) };

export const useUpdates = create<UpdateStore>()((set, get) => ({
  settings: null,
  state: { phase: "IDLE" },
  error: null,
  postponed: null,
  panelOpen: false,

  async load() {
    set({ settings: await updateSettings().catch(() => ({ autoCheck: true, introSeen: false })) });
  },

  async save(change) {
    const current = get().settings ?? { autoCheck: true, introSeen: false };
    const wanted = { ...current, ...change };
    // Shown at once; a failure to save is reported, and the next start reads the file.
    set({ settings: wanted, error: null });
    try {
      set({ settings: await saveUpdateSettings(wanted) });
    } catch (error) {
      set({ error: failed(error) });
    }
  },

  async check(quiet = false) {
    const { state } = get();
    if (state.phase === "CHECKING" || state.phase === "DOWNLOADING" || state.phase === "INSTALLED") {
      return;
    }
    set({ state: { phase: "CHECKING" }, ...(quiet ? {} : { error: null }) });
    try {
      const found = await checkUpdate();
      set({
        state:
          found.state === "AVAILABLE"
            ? { phase: "AVAILABLE", update: found }
            : { phase: "CURRENT", current: found.current },
        error: null,
      });
    } catch (error) {
      // What was known before stays.
      set({ state, ...(quiet ? {} : { error: failed(error) }) });
    }
  },

  async install() {
    const { state } = get();
    if (state.phase !== "AVAILABLE") return;
    set({ state: { phase: "DOWNLOADING", update: state.update, progress: null }, error: null });
    try {
      const version = await installUpdate((progress) => {
        const now = get().state;
        if (now.phase === "DOWNLOADING") set({ state: { ...now, progress } });
      });
      set({ state: { phase: "INSTALLED", version } });
    } catch (error) {
      set({ state, error: failed(error) });
    }
  },

  async restart() {
    set({ error: null });
    try {
      await restartApp();
    } catch (error) {
      set({ error: failed(error) });
    }
  },

  postpone() {
    const { state } = get();
    if (state.phase === "AVAILABLE") set({ postponed: state.update.version, error: null });
  },

  setPanel(panelOpen) {
    set({ panelOpen });
  },
}));

/**
 * Reads the settings, then checks after `FIRST_CHECK_MS` and every `CHECK_EVERY_MS` while
 * automatic checks are on. Returns the function that stops it.
 */
export function startUpdateChecks(): () => void {
  let ended = false;
  let timer: number | undefined;
  const next = (delay: number) => {
    timer = window.setTimeout(() => {
      if (ended) return;
      if (useUpdates.getState().settings?.autoCheck) void useUpdates.getState().check(true);
      next(CHECK_EVERY_MS);
    }, delay);
  };
  void useUpdates
    .getState()
    .load()
    .then(() => {
      if (!ended) next(FIRST_CHECK_MS);
    });
  return () => {
    ended = true;
    window.clearTimeout(timer);
  };
}

/** Whole percent, or `null` while the size is not known. */
export function percent(progress: UpdateProgress | null): number | null {
  if (!progress?.total) return null;
  return Math.min(100, Math.floor((progress.received / progress.total) * 100));
}

/** The first lines of the release notes, without Markdown marks. */
export function noteLines(notes: string | null, most = 4): string[] {
  return (notes ?? "")
    .split("\n")
    .map((line) => line.replace(/^\s*(?:[-*]|#+)\s*/, "").trim())
    .filter(Boolean)
    .slice(0, most);
}
