import type { ReactNode } from "react";
import { useCapture, useView } from "../lib/capture";
import { t } from "../lib/i18n";
import { cameraLabel, count, streamId } from "../lib/packets";

const NONE = "—";
const seconds = (ms: number) => (ms / 1000).toFixed(1);
const twoDigits = (value: number) => String(value).padStart(2, "0");

export function Stats() {
  const { latest } = useView();
  const focusedId = useCapture((state) => state.focusedStream);
  const ended = useCapture((state) => state.run?.phase === "ENDED");
  const expected = useCapture((state) => state.run?.request.expectedRate ?? null);

  const metrics = latest?.metrics;
  const streams = metrics?.streams ?? [];
  const focused = streams.find((stream) => streamId(stream.key) === focusedId);
  const stale = focused?.activity === "STALE" && !ended;
  const active = streams.filter((stream) => stream.activity !== "STALE").length;
  const cameras = new Set(streams.map((stream) => stream.key.cameraId)).size;
  const sum = (field: "checksumErrors" | "validPackets") =>
    streams.reduce((total, stream) => total + stream[field], 0);
  const checksumErrors = metrics && sum("checksumErrors") + metrics.unattributedChecksumErrors;

  let rateNote = t("stat.noData");
  if (focused) {
    if (stale) rateNote = t("stat.staleNote", { seconds: seconds(focused.lastSeenAgeMs) });
    else if (ended) rateNote = t("stat.lastNote");
    else if (focused.pps === null) rateNote = t("stat.measuring");
    else if (expected === null) rateNote = t("stat.noExpected");
    else rateNote = t("stat.expected", { rate: expected });
  }

  return (
    <div className="stats">
      <Stat
        label={t("stat.streams")}
        value={metrics && !ended ? twoDigits(active) : NONE}
        unit={metrics && `/ ${twoDigits(streams.length)}`}
        note={metrics ? t("stat.streamsNote", { count: cameras }) : t("stat.noData")}
        dot={active > 0 && !ended ? "ok" : "neutral"}
      />
      <Stat
        label={
          focused
            ? `${t("stat.rate")} · ${cameraLabel(focused.key.cameraId)}`
            : t("stat.rate")
        }
        value={focused?.pps?.toFixed(2) ?? NONE}
        unit={focused?.pps != null && "pps"}
        note={rateNote}
        tone={ended || focused?.pps == null ? "" : stale ? "warn" : "ok"}
      />
      <Stat
        label={t("stat.jitter")}
        value={focused?.interarrivalJitterMs?.toFixed(2) ?? NONE}
        unit={focused?.interarrivalJitterMs != null && "ms"}
        note={
          focused?.interarrivalJitterMs != null
            ? t("stat.jitterNote", { seconds: seconds(focused.windowMs) })
            : t("stat.noData")
        }
      />
      <Stat
        label={t("stat.checksum")}
        value={checksumErrors === undefined ? NONE : twoDigits(checksumErrors)}
        note={
          metrics
            ? t("stat.checksumNote", { count: count(sum("validPackets")) })
            : t("stat.noData")
        }
        tone={checksumErrors ? "warn" : ""}
      />
    </div>
  );
}

interface StatProps {
  label: string;
  value: string;
  unit?: ReactNode;
  note: string;
  tone?: string;
  dot?: string;
}

function Stat({ label, value, unit, note, tone = "", dot }: StatProps) {
  return (
    <div className="stat" role="group" aria-label={label}>
      <div className="statlabel">
        {dot && <i className={`dot ${dot}`} />}
        {label}
      </div>
      <div className={`statvalue ${tone}`}>
        {value}
        {unit && <span className="unit">{unit}</span>}
      </div>
      <div className="statnote" title={note}>
        {note}
      </div>
    </div>
  );
}
