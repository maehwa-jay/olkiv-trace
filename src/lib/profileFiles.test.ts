import { beforeEach, expect, test, vi } from "vitest";
import { exportProfiles, importProfiles, listProfiles, previewProfileImport } from "./api";
import { MAX_IMPORT_BYTES } from "./contracts";
import {
  importCandidates,
  profileExport,
  profileExportErrors,
  profileList,
  storeErrors,
} from "./contracts.samples";
import { profileFileErrorText } from "./errors";
import { initialProfileFiles, useProfileFiles } from "./profileFiles";
import { initialProfiles, useProfiles } from "./profiles";

vi.mock("./api", () => ({
  exportProfiles: vi.fn(),
  importProfiles: vi.fn(),
  listProfiles: vi.fn(),
  previewProfileImport: vi.fn(),
  revealRecording: vi.fn(),
}));

const files = () => useProfileFiles.getState();

/** Only what the store uses, so that a test can have a file of any size. */
const picked = (content: string | Uint8Array, size?: number) => {
  const bytes = typeof content === "string" ? new TextEncoder().encode(content) : content;
  const arrayBuffer = vi.fn(async () => bytes.slice().buffer);
  return { name: "site.json", size: size ?? bytes.length, arrayBuffer } as unknown as File;
};

beforeEach(() => {
  vi.resetAllMocks();
  useProfileFiles.setState(initialProfileFiles);
  useProfiles.setState({ ...initialProfiles, profiles: profileList.profiles });
  vi.mocked(listProfiles).mockResolvedValue(profileList);
});

test("the text of the file is previewed, and the same text is imported after the confirmation", async () => {
  vi.mocked(previewProfileImport).mockResolvedValue(importCandidates);
  vi.mocked(importProfiles).mockResolvedValue([4, 5, 6]);
  const text = '{ "name": "로봇암" }\n';
  await files().preview(picked(text));
  expect(previewProfileImport).toHaveBeenCalledExactlyOnceWith(text);
  expect(files().panel).toMatchObject({ file: "site.json", candidates: importCandidates });
  expect(importProfiles).not.toHaveBeenCalled();

  await files().confirmImport();
  expect(importProfiles).toHaveBeenCalledExactlyOnceWith(text);
  expect(files()).toMatchObject({ panel: null, error: null, done: { kind: "IMPORTED", count: 3 } });
  expect(listProfiles).toHaveBeenCalledOnce();
});

test("a file that is too large is not read, and damaged text does not reach Rust", async () => {
  const large = picked("", MAX_IMPORT_BYTES + 1);
  await files().preview(large);
  expect(large.arrayBuffer).not.toHaveBeenCalled();
  expect(files().error?.reason).toEqual({ code: "IMPORT_REJECTED", reason: { code: "TOO_LARGE" } });

  // 0xff occurs in no UTF-8 text. UTF-16 is refused in the same way.
  await files().preview(picked(new Uint8Array([0x22, 0xff, 0x22])));
  expect(files().error?.reason).toEqual({ code: "IMPORT_REJECTED", reason: { code: "MALFORMED" } });

  const gone = picked("{}");
  vi.mocked(gone.arrayBuffer).mockRejectedValue(new DOMException("gone"));
  await files().preview(gone);
  expect(files().error).toEqual({ action: "import", reason: { code: "FILE_GONE" } });

  expect(previewProfileImport).not.toHaveBeenCalled();
  await files().confirmImport();
  expect(importProfiles).not.toHaveBeenCalled();
});

test("a cancelled, refused or empty file cannot be confirmed", async () => {
  vi.mocked(previewProfileImport).mockResolvedValueOnce(importCandidates);
  await files().preview(picked("{}"));
  files().close();
  await files().confirmImport();

  // The second file is refused, so the first one must be gone.
  vi.mocked(previewProfileImport).mockResolvedValueOnce(importCandidates);
  await files().preview(picked("{}"));
  vi.mocked(previewProfileImport).mockRejectedValueOnce({ code: "TOO_MANY_PROFILES" });
  await files().preview(picked("{}"));
  expect(files().error?.reason).toEqual({ code: "TOO_MANY_PROFILES" });
  await files().confirmImport();

  vi.mocked(previewProfileImport).mockResolvedValueOnce([]);
  await files().preview(picked("{}"));
  await files().confirmImport();
  expect(importProfiles).not.toHaveBeenCalled();
});

test("only the chosen profiles are exported, in the order of the list and once", async () => {
  files().offerExport();
  const ids = profileList.profiles.map(({ id }) => id);
  expect(files().panel).toEqual({ kind: "EXPORT", ids });
  expect(exportProfiles).not.toHaveBeenCalled();

  files().choose(1, false);
  files().choose(2, false);
  files().choose(1, true);
  let finish = (_: typeof profileExport) => {};
  vi.mocked(exportProfiles).mockReturnValue(new Promise((resolve) => (finish = resolve)));
  const first = files().writeExport();
  await files().writeExport();
  files().close();
  files().choose(2, true);
  expect(files().panel).not.toBeNull();
  finish(profileExport);
  await first;
  expect(exportProfiles).toHaveBeenCalledExactlyOnceWith(
    [1, 3],
    expect.stringMatching(/^profiles_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d$/),
  );
  expect(files()).toMatchObject({ panel: null, done: { kind: "EXPORTED", file: profileExport } });
});

test("a failed export keeps the choice", async () => {
  files().offerExport();
  files().choose(2, false);
  vi.mocked(exportProfiles).mockRejectedValue({ code: "STORAGE_FULL" });
  await files().writeExport();
  expect(files()).toMatchObject({
    panel: { kind: "EXPORT", ids: [1, 3] },
    error: { action: "export", reason: { code: "STORAGE_FULL" } },
    busy: false,
  });
});

test("every error of a profile file has a complete sentence", () => {
  for (const error of [...storeErrors, ...profileExportErrors, { code: "FILE_GONE" } as const]) {
    expect(profileFileErrorText(error)).toMatch(/^[A-Z“-][^{}]*\.$/);
  }
});
