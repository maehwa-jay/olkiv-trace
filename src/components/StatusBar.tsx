import { useEffect, useState } from "react";
import { appInfo } from "../lib/api";
import { findAdapter, useCapture } from "../lib/capture";
import type { AppInfo } from "../lib/contracts";
import { useRunningSignal } from "../lib/generator";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
import { fileSize } from "../lib/recordings";
import { useUpdates } from "../lib/update";

const linkTone = { UP: "ok", DOWN: "bad", UNKNOWN: "neutral", ABSENT: "bad" };

/** Counters stay live while the display is paused. */
export function StatusBar() {
  const { nics, nicsError, run, draft, live } = useCapture();
  const signal = useRunningSignal();
  const update = useUpdates((state) => state.state);
  const openUpdates = useUpdates((state) => state.setPanel);
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    appInfo().then(setInfo, (error: unknown) => {
      console.error("app_info failed", error);
    });
  }, []);

  const active = run !== null && run.phase !== "ENDED";
  const source = active ? run.request.source : draft;
  const known = nics !== null && nicsError === null;
  const link = known
    ? (findAdapter(nics, source.interface ?? "")?.link ?? "ABSENT")
    : "UNKNOWN";

  const recording = live.latest?.recording;
  const relay = live.latest?.relay;
  const stats = live.latest?.stats;
  const number = (value: number | null | undefined) => (value == null ? "—" : count(value));
  const skipped = stats?.skippedFrames;

  return (
    <footer className="footer">
      <div className="group">
        {relay?.state === "RUNNING" && (
          <span className="mono warn" data-testid="relay-on" title={t("relay.receiptNote")}>
            <i className="dot" />{" "}
            {t("footer.relay", { destination: relay.path.destination, count: count(relay.sent) })}
          </span>
        )}
        {recording?.state === "RECORDING" && (
          <span className="mono bad">
            <i className="dot" />{" "}
            {t("footer.recording", {
              count: count(recording.records),
              size: fileSize(recording.bytes),
            })}
          </span>
        )}
        {recording && recording.missed > 0 && (
          <span className="mono warn" title={t("footer.missedNote")}>
            {t("footer.missed", { count: count(recording.missed) })}
          </span>
        )}
        {source.interface ? (
          <span className={linkTone[link]}>
            <i className="dot" />{" "}
            {t("footer.link", { name: source.interface, state: t(`link.${link}`) })}
          </span>
        ) : (
          <span>
            {t(source.provider === "PCAP" ? "footer.noInterface" : "footer.allInterfaces")}
          </span>
        )}
        <span className="mono">
          {t("footer.received", { count: number(stats?.receivedPackets) })}
        </span>
        <span
          className={`mono ${stats?.queueDrops ? "warn" : ""}`}
          title={t("footer.queueDropsNote")}
        >
          {t("footer.queueDrops", { count: number(stats?.queueDrops) })}
        </span>
        <span
          className={`mono ${stats?.kernelDrops ? "warn" : ""}`}
          title={t("footer.kernelDropsNote")}
        >
          {t("footer.kernelDrops", { count: number(stats?.kernelDrops) })}
        </span>
        <span className="mono" title={t("footer.evictedNote")}>
          {t("footer.evicted", { count: number(stats && live.history.evicted) })}
        </span>
        {skipped && (
          <span className="mono" title={t("footer.skippedNote", { ...skipped })}>
            {t("footer.skipped", {
              count: count(Object.values(skipped).reduce((sum, value) => sum + value, 0)),
            })}
          </span>
        )}
      </div>
      <div className="group">
        {relay?.state !== "RUNNING" && !signal && <span>{t("status.localOnly")}</span>}
        {(update.phase === "AVAILABLE" || update.phase === "INSTALLED") && (
          <span className="mono ok" data-testid="update-ready">
            <i className="dot" />{" "}
            {t("footer.update", {
              version: update.phase === "AVAILABLE" ? update.update.version : update.version,
            })}
          </span>
        )}
        <button
          type="button"
          className="mono footer-version"
          title={t("update.panelTitle")}
          onClick={() => openUpdates(!useUpdates.getState().panelOpen)}
        >
          {info ? `v${info.version} · ${info.os} ${info.arch}` : t("status.versionUnknown")}
        </button>
      </div>
    </footer>
  );
}
