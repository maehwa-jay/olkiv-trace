import { useCapture, useCaptureStatus } from "../lib/capture";
import { errorText, storageText } from "../lib/errors";
import { t } from "../lib/i18n";
import { count, duration } from "../lib/packets";
import { fileSize, useRecordings } from "../lib/recordings";
import { statusTone } from "./Toolbar";

export function Notices() {
  const { run, error, live, paused, edit } = useCapture();
  const status = useCaptureStatus();
  const { latest } = live;

  let text: string | null = null;
  switch (status) {
    case "WAITING":
    case "NO_VALID_D1":
    case "STOPPED":
    case "HELD":
    case "PERMISSION_DENIED":
      text = t(`notice.${status}`);
      break;
    case "STALE": {
      const ages = latest!.metrics.streams.map((stream) => stream.lastSeenAgeMs);
      text = t("notice.STALE", { seconds: (Math.min(...ages) / 1000).toFixed(1) });
      break;
    }
    case "DISCONNECTED":
      text = t("notice.DISCONNECTED", { name: run?.request.source.interface ?? t("unknown") });
      break;
    case "FAILED":
      if (latest?.stats.state === "FAILED") text = errorText(latest.stats.error);
      break;
  }
  const refused = error && status !== "PERMISSION_DENIED" ? errorText(error) : null;

  return (
    <>
      {text && (
        <div className={`notice ${statusTone[status]}`} data-status={status}>
          <span>{text}</span>
          {status === "PERMISSION_DENIED" && (
            <button
              type="button"
              className="toolbtn"
              onClick={() => edit({ provider: "DIRECT_UDP" })}
            >
              {t("notice.useDirectUdp")}
            </button>
          )}
        </div>
      )}
      {refused && (
        <div className="notice bad" role="alert">
          {refused}
        </div>
      )}
      {paused && (
        <div className="notice warn" data-status="PAUSED">
          {t(run?.phase === "ENDED" ? "notice.pausedEnded" : "notice.paused", {
            count: count(
              (latest?.stats.receivedPackets ?? 0) - (paused.latest?.stats.receivedPackets ?? 0),
            ),
          })}
        </div>
      )}
      <RecordingNotice />
      <GapNotice />
      <NicsNotice />
    </>
  );
}

/** Anything that keeps packets out of the recording. */
export function RecordingNotice() {
  const recording = useCapture((state) => state.live.latest?.recording);
  const error = useRecordings((state) => state.error);
  let text: string | null = null;
  if (recording?.state === "SIZE_LIMIT_REACHED") {
    const { file, maxBytes } = recording;
    text = t("recording.SIZE_LIMIT_REACHED", { file, limit: fileSize(maxBytes) });
  } else if (recording?.state === "FAILED") {
    const { file, error } = recording;
    text = t("recording.FAILED", { file, reason: storageText(error) });
  } else if (recording && recording.missed > 0) {
    text = t("recording.missed", { count: count(recording.missed) });
  }
  return (
    <>
      {text && (
        <div
          className={`notice ${recording?.state === "FAILED" ? "bad" : "warn"}`}
          data-testid="recording"
        >
          {text}
        </div>
      )}
      {error && (
        <div className="notice bad" role="alert">
          {errorText(error)}
        </div>
      )}
    </>
  );
}

/** Time in which the app itself did not listen. It is not a fault of the sender. */
export function GapNotice() {
  const gaps = useCapture((state) => state.live.latest?.gaps);
  const closed = gaps?.filter((gap) => gap.toMs !== null) ?? [];
  const last = closed.at(-1);
  if (!last) return null;
  const total = closed.reduce((sum, { fromMs, toMs }) => sum + toMs! - fromMs, 0);
  return (
    <div className="notice warn" data-testid="gaps">
      {t("notice.gaps", {
        count: closed.length,
        seconds: (total / 1000).toFixed(1),
        at: duration(last.fromMs),
      })}
    </div>
  );
}

export function NicsNotice() {
  const nicsError = useCapture((state) => state.nicsError);
  return (
    nicsError && (
      <div className="notice warn" data-status="NICS">
        {t("notice.nicsFailed", { reason: errorText(nicsError) })}
      </div>
    )
  );
}
