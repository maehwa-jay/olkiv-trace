import { beforeEach, expect, test, vi } from "vitest";
import { exportRecording, listRecordings, startRecording, stopRecording } from "./api";
import { initialCapture, useCapture } from "./capture";
import type { Run } from "./capture";
import { captureBatch, exports, recordingList, recordingStatuses } from "./contracts.samples";
import type { CaptureBatch, RecordingStatus } from "./contracts";
import {
  SIZE_LIMITS,
  fileSize,
  initialRecordings,
  recordingName,
  useRecordings,
} from "./recordings";

vi.mock("./api", () => ({
  startRecording: vi.fn(),
  stopRecording: vi.fn(),
  listRecordings: vi.fn(),
  exportRecording: vi.fn(),
  revealRecording: vi.fn(),
}));

const [recording, stopped] = recordingStatuses as RecordingStatus[];
const batch: CaptureBatch = captureBatch;

/** A running capture with or without a recording. */
function capture(status: RecordingStatus | null, sessionId = 7) {
  useCapture.setState(({ live }) => ({
    run: { request: {}, sessionId, phase: "RUNNING" } as Run,
    live: { ...live, latest: { ...batch, recording: status } },
  }));
}
const shown = () => useCapture.getState().live.latest?.recording;

beforeEach(() => {
  vi.resetAllMocks();
  useCapture.setState(initialCapture);
  useRecordings.setState(initialRecordings);
});

test("a recording is named after the label and the local time", () => {
  const now = new Date(2026, 0, 2, 3, 4, 5);
  expect(recordingName("", now)).toBe("capture_2026-01-02_03-04-05");
  expect(recordingName(" Stage A ", now)).toBe("Stage A_2026-01-02_03-04-05");
});

test("sizes are short and never rounded to a thousand of a unit", () => {
  expect([0, 999, 1_000, 1_550, 999_949, 999_950, 100_000_000].map(fileSize)).toEqual([
    "0 B",
    "999 B",
    "1 kB",
    "1.6 kB",
    "999.9 kB",
    "1 MB",
    "100 MB",
  ]);
  expect(SIZE_LIMITS.map(fileSize)).toEqual(["100 MB", "1 GB", "10 GB"]);
  expect(fileSize(2_000_000_000_000)).toBe("2000 GB");
});

test("nothing is recorded without a running capture", async () => {
  await useRecordings.getState().toggle();
  capture(null);
  useCapture.setState({ run: { request: {}, sessionId: 7, phase: "ENDED" } as Run });
  await useRecordings.getState().toggle();
  expect(startRecording).not.toHaveBeenCalled();
});

test("the button starts and stops, and its answer shows before the next batch", async () => {
  capture(null);
  useRecordings.getState().setLabel("Stage");
  useRecordings.getState().setLimit(SIZE_LIMITS[0]);
  vi.mocked(startRecording).mockResolvedValueOnce(recording!);
  const starting = useRecordings.getState().toggle();
  // A second click before the answer.
  await useRecordings.getState().toggle();
  await starting;
  expect(startRecording).toHaveBeenCalledExactlyOnceWith(
    7,
    expect.stringMatching(/^Stage_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d$/),
    100_000_000,
  );
  expect(shown()).toEqual(recording);

  vi.mocked(stopRecording).mockResolvedValueOnce(stopped!);
  await useRecordings.getState().toggle();
  expect(stopRecording).toHaveBeenCalledExactlyOnceWith(7);
  expect(shown()).toEqual(stopped);
});

test("an answer for a replaced capture is not shown", async () => {
  capture(null);
  vi.mocked(startRecording).mockImplementationOnce(async () => {
    capture(null, 8);
    return recording!;
  });
  await useRecordings.getState().toggle();
  expect(shown()).toBeNull();
});

test("a refusal is kept until the next capture", async () => {
  capture(null);
  const error = { code: "STORAGE_FULL" } as const;
  vi.mocked(startRecording).mockRejectedValueOnce(error);
  await useRecordings.getState().toggle();
  expect(useRecordings.getState()).toMatchObject({ error, busy: false });
  expect(shown()).toBeNull();
  capture(null, 8);
  expect(useRecordings.getState().error).toBeNull();
});

test("an export names its file, and a failed one shows no result", async () => {
  vi.mocked(listRecordings).mockResolvedValue(recordingList);
  useRecordings.getState().select("stage.jsonl");
  vi.mocked(exportRecording).mockResolvedValueOnce(exports[0]!);
  await useRecordings.getState().exportSelected("CSV");
  expect(exportRecording).toHaveBeenCalledWith("stage.jsonl", "CSV");
  expect(useRecordings.getState()).toMatchObject({ exported: exports[0], list: recordingList });

  const listError = { code: "STORAGE_FULL" } as const;
  vi.mocked(exportRecording).mockRejectedValueOnce(listError);
  await useRecordings.getState().exportSelected("JSON");
  expect(useRecordings.getState()).toMatchObject({ exported: null, listError, exporting: false });
});
