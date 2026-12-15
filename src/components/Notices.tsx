import { useCapture, useCaptureStatus } from "../lib/capture";
import { errorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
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
      <NicsNotice />
    </>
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
