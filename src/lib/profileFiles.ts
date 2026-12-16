import { create } from "zustand";
import { exportProfiles, importProfiles, previewProfileImport, revealRecording } from "./api";
import type { ProfileExportCommandError } from "./api";
import { MAX_IMPORT_BYTES } from "./contracts";
import type { ImportCandidate, ProfileExport } from "./contracts";
import { useProfiles } from "./profiles";
import { recordingName } from "./recordings";

export type ProfileFileError = ProfileExportCommandError | { code: "FILE_GONE" };

export type FilePanel =
  /** The profiles chosen for the next file. */
  | { kind: "EXPORT"; ids: number[] }
  /** `candidates` is `null` while Rust has not accepted the document. */
  | { kind: "IMPORT"; file: string; document: string; candidates: ImportCandidate[] | null };

interface ProfileFileStore {
  panel: FilePanel | null;
  busy: boolean;
  error: { action: "import" | "export" | "reveal"; reason: ProfileFileError } | null;
  /** The last result. */
  done: { kind: "EXPORTED"; file: ProfileExport } | { kind: "IMPORTED"; count: number } | null;

  /** Offers every saved profile. Writes nothing. */
  offerExport(): void;
  choose(id: number, chosen: boolean): void;
  writeExport(): Promise<void>;
  /** Reads the file and shows what it would add. Saves nothing. */
  preview(file: File): Promise<void>;
  confirmImport(): Promise<void>;
  reveal(): Promise<void>;
  close(): void;
}

export const initialProfileFiles = {
  panel: null,
  busy: false,
  error: null,
  done: null,
} satisfies Partial<ProfileFileStore>;

const rejected = (code: "TOO_LARGE" | "MALFORMED"): ProfileFileError => ({
  code: "IMPORT_REJECTED",
  reason: { code },
});

async function read(file: File): Promise<string> {
  // Before reading, because a file of any size can be picked.
  if (file.size > MAX_IMPORT_BYTES) throw rejected("TOO_LARGE");
  const bytes = await file.arrayBuffer().catch(() => {
    throw { code: "FILE_GONE" } satisfies ProfileFileError;
  });
  try {
    // Without `fatal`, damaged bytes in a name would be replaced and go unnoticed.
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    throw rejected("MALFORMED");
  }
}

export const useProfileFiles = create<ProfileFileStore>()((set, get) => {
  const attempt = async (
    action: "import" | "export" | "reveal",
    work: () => Promise<Partial<ProfileFileStore>>,
  ) => {
    if (get().busy) return;
    set({ busy: true, error: null });
    try {
      set(await work());
    } catch (error) {
      set({ error: { action, reason: error as ProfileFileError } });
    } finally {
      set({ busy: false });
    }
  };

  return {
    ...initialProfileFiles,

    offerExport() {
      const ids = useProfiles.getState().profiles?.map(({ id }) => id) ?? [];
      if (!get().busy) set({ panel: { kind: "EXPORT", ids }, error: null, done: null });
    },

    choose(id, chosen) {
      const { panel, busy } = get();
      if (busy || panel?.kind !== "EXPORT") return;
      const others = panel.ids.filter((other) => other !== id);
      set({ panel: { ...panel, ids: chosen ? [...others, id] : others }, error: null });
    },

    writeExport: () =>
      attempt("export", async () => {
        const { panel } = get();
        if (panel?.kind !== "EXPORT" || panel.ids.length === 0) return {};
        // In the order of the list, not of the clicks.
        const ids = panel.ids.toSorted((a, b) => a - b);
        const file = await exportProfiles(ids, recordingName("profiles", new Date()));
        return { panel: null, done: { kind: "EXPORTED", file } };
      }),

    preview: (file) =>
      attempt("import", async () => {
        const panel = { kind: "IMPORT", file: file.name, document: "", candidates: null } as const;
        set({ panel, done: null });
        const document = await read(file);
        const candidates = await previewProfileImport(document);
        return { panel: { ...panel, document, candidates } };
      }),

    confirmImport: () =>
      attempt("import", async () => {
        const { panel } = get();
        if (panel?.kind !== "IMPORT" || !panel.candidates?.length) return {};
        const { length: count } = await importProfiles(panel.document);
        // It reports its own error. The profiles are saved in any case.
        await useProfiles.getState().refresh();
        return { panel: null, done: { kind: "IMPORTED", count } };
      }),

    reveal: () =>
      attempt("reveal", async () => {
        const { done } = get();
        if (done?.kind === "EXPORTED") await revealRecording(done.file.file);
        return {};
      }),

    close() {
      if (!get().busy) set({ panel: null, error: null, done: null });
    },
  };
});
