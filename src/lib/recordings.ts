import { create } from "zustand";
import {
  exportRecording,
  listRecordings,
  revealRecording,
  startRecording,
  stopRecording,
} from "./api";
import type { CaptureCommandError, RecordingCommandError } from "./api";
import { useCapture } from "./capture";
import type { ExportFormat, Exported, RecordingList, RecordingStatus } from "./contracts";

const MB = 1_000_000;
/** In bytes. The second one is the default. */
export const SIZE_LIMITS = [100 * MB, 1_000 * MB, 10_000 * MB] as const;

interface RecordingsStore {
  /** The name of new recordings as typed. Rust checks it. */
  label: string;
  maxBytes: number;
  /** A start or a stop that has not been answered yet. */
  busy: boolean;
  /** The last start or stop that was refused. */
  error: CaptureCommandError | null;

  list: RecordingList | null;
  selected: string | null;
  exporting: boolean;
  /** The last export of the selected file. */
  exported: Exported | null;
  /** The last refusal of a command for the folder or a file in it. */
  listError: RecordingCommandError | null;

  setLabel(label: string): void;
  setLimit(maxBytes: number): void;
  toggle(): Promise<void>;
  refresh(): Promise<void>;
  select(file: string): void;
  exportSelected(format: ExportFormat): Promise<void>;
  reveal(): Promise<void>;
}

const pad = (value: number) => String(value).padStart(2, "0");

/** For example `capture_2026-12-16_14-05-09`, in local time. */
export function recordingName(label: string, now: Date): string {
  const date = [now.getFullYear(), pad(now.getMonth() + 1), pad(now.getDate())].join("-");
  const time = [now.getHours(), now.getMinutes(), now.getSeconds()].map(pad).join("-");
  return `${label.trim() || "capture"}_${date}_${time}`;
}

/** Local date and time to the second. */
export const when = (unixMillis: number) => new Date(unixMillis).toLocaleString("sv-SE");

/** In decimal units, as Finder shows it. */
export function fileSize(bytes: number): string {
  if (bytes < 1_000) return `${bytes} B`;
  const units = ["kB", "MB", "GB"] as const;
  let value = bytes / 1_000;
  let unit = 0;
  // 999.95 would be shown as 1000.0.
  while (value >= 999.95 && unit < units.length - 1) {
    value /= 1_000;
    unit += 1;
  }
  return `${value.toFixed(1).replace(/\.0$/, "")} ${units[unit]}`;
}

export const initialRecordings = {
  label: "",
  maxBytes: SIZE_LIMITS[1],
  busy: false,
  error: null,
  list: null,
  selected: null,
  exporting: false,
  exported: null,
  listError: null,
} satisfies Partial<RecordingsStore>;

/** Shows the answer of a command at once. The next batch confirms it. */
function show(sessionId: number, recording: RecordingStatus) {
  useCapture.setState(({ live, run }) =>
    live.latest && run?.sessionId === sessionId
      ? { live: { ...live, latest: { ...live.latest, recording } } }
      : {},
  );
}

export const useRecordings = create<RecordingsStore>()((set, get) => ({
  ...initialRecordings,

  setLabel(label) {
    set({ label, error: null });
  },

  setLimit(maxBytes) {
    set({ maxBytes, error: null });
  },

  async toggle() {
    const { run, live } = useCapture.getState();
    const { busy, label, maxBytes } = get();
    if (busy || run?.phase !== "RUNNING" || run.sessionId === null) return;
    const { sessionId } = run;
    set({ busy: true, error: null });
    try {
      const recording = live.latest?.recording?.state === "RECORDING";
      show(
        sessionId,
        recording
          ? await stopRecording(sessionId)
          : await startRecording(sessionId, recordingName(label, new Date()), maxBytes),
      );
    } catch (error) {
      set({ error: error as CaptureCommandError });
    } finally {
      set({ busy: false });
    }
  },

  async refresh() {
    try {
      const list = await listRecordings();
      set({ list, listError: null });
    } catch (error) {
      set({ listError: error as RecordingCommandError });
    }
  },

  select(file) {
    if (get().exporting) return;
    set({ selected: file, exported: null, listError: null });
  },

  async exportSelected(format) {
    const { selected, exporting } = get();
    if (!selected || exporting) return;
    set({ exporting: true, exported: null, listError: null });
    try {
      set({ exported: await exportRecording(selected, format) });
      await get().refresh();
    } catch (error) {
      set({ listError: error as RecordingCommandError });
    } finally {
      set({ exporting: false });
    }
  },

  async reveal() {
    const { selected } = get();
    if (!selected) return;
    try {
      await revealRecording(selected);
      set({ listError: null });
    } catch (error) {
      set({ listError: error as RecordingCommandError });
    }
  },
}));

// A refusal belongs to the capture it was given for.
useCapture.subscribe(({ run }, { run: before }) => {
  if (run?.sessionId !== before?.sessionId) useRecordings.setState({ error: null });
});
