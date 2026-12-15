import { useCapture, useView } from "../lib/capture";
import type { D1Frame, ObservedPacket } from "../lib/contracts";
import { t } from "../lib/i18n";
import {
  cameraLabel,
  clockTime,
  count,
  endpoint,
  packetKind,
  payloadLength,
  streamId,
} from "../lib/packets";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";

const MAX_SHOWN_BYTES = 1024;
const BYTES_PER_LINE = 10;
const U24_MAX = 0xff_ffff;
const hexByte = (value: number) => value.toString(16).toUpperCase().padStart(2, "0");

/** Shows the selected packet, whatever arrives or leaves the table meanwhile. */
export function Inspector() {
  const packet = useCapture((state) => state.selected);
  return (
    <aside className="inspector" aria-label={t("inspector.title")}>
      {packet ? (
        <Details packet={packet} />
      ) : (
        <>
          <div className="inspect-head">
            <h2>{t("inspector.title")}</h2>
          </div>
          <div className="inspect-section tiny">{t("inspector.empty")}</div>
        </>
      )}
    </aside>
  );
}

const pillTone = { D1: "ok", INVALID_D1: "warn", OTHER: "other" };

function Details({ packet }: { packet: ObservedPacket }) {
  const { d1, d1Error, flow } = packet;
  const kind = packetKind(packet);
  const source = endpoint(flow.src);
  const length = payloadLength(packet);

  let checksum = { text: t("inspector.notApplicable"), tone: "" };
  if (d1) checksum = { text: t("inspector.pass"), tone: "ok" };
  else if (d1Error?.code === "CHECKSUM_MISMATCH")
    checksum = { text: t("inspector.fail"), tone: "bad" };

  return (
    <>
      <div className="inspect-head">
        <div className="row">
          <h2>{t("inspector.title")}</h2>
          <span className={`pill ${pillTone[kind]}`}>
            <i className="dot" /> {t(`inspector.${kind}`)}
          </span>
        </div>
        <div className="tiny mono">
          # {packet.seq} · {clockTime(packet.unixMicros)}
        </div>
      </div>
      <div className="inspect-section">
        <h3>{t("inspector.transport")}</h3>
        <dl className="kv">
          <dt>{t("inspector.source")}</dt>
          <dd>{source.address}</dd>
          <dt>{t("inspector.sourcePort")}</dt>
          <dd>{source.port}</dd>
          <dt>{t("inspector.destination")}</dt>
          <dd>{flow.dst.address ?? t("unknown")}</dd>
          <dt>{t("inspector.port")}</dt>
          <dd>{flow.dst.port}</dd>
          <dt>{t("inspector.length")}</dt>
          <dd>{t("inspector.bytes", { count: length })}</dd>
          <dt>{t("inspector.messageType")}</dt>
          <dd>{kind === "OTHER" ? "—" : "0xD1"}</dd>
          <dt>{t("inspector.checksum")}</dt>
          <dd className={checksum.tone}>{checksum.text}</dd>
        </dl>
      </div>
      {d1 && <Transform frame={d1} />}
      <Payload hex={packet.payloadHex} marked={d1 !== null} />
      <Findings packet={packet} />
      <div className="inspect-section tiny">{t("inspector.scope")}</div>
    </>
  );
}

function Transform({ frame }: { frame: D1Frame }) {
  const values = [
    { label: "X / mm", value: frame.xMm, axis: "x" },
    { label: "Y / mm", value: frame.yMm, axis: "y" },
    { label: "Z / mm", value: frame.zMm, axis: "z" },
    { label: "PAN / °", value: frame.panDeg },
    { label: "TILT / °", value: frame.tiltDeg },
    { label: "ROLL / °", value: frame.rollDeg },
  ];
  const lens = [
    { label: t("inspector.zoom"), value: frame.zoomRaw },
    { label: t("inspector.focus"), value: frame.focusRaw },
  ];
  return (
    <div className="inspect-section" data-testid="transform">
      <div className="row">
        <h3>{t("inspector.transform")}</h3>
        <span className="tiny">{cameraLabel(frame.cameraId)}</span>
      </div>
      <div className="posegrid">
        {values.map(({ label, value, axis = "" }) => (
          <div className="pose" key={label}>
            <span className={axis}>{label}</span>
            <strong>{value.toFixed(3)}</strong>
          </div>
        ))}
      </div>
      {lens.map(({ label, value }) => (
        <div className="lens-row" key={label} title={t("inspector.rawScale")}>
          <span className="lens-label">{label}</span>
          <svg className="bar" aria-hidden="true">
            <rect width={`${(value / U24_MAX) * 100}%`} height="4" />
          </svg>
          <span>{count(value)}</span>
        </div>
      ))}
    </div>
  );
}

/** `marked` highlights the D1 header and checksum bytes. */
function Payload({ hex, marked }: { hex: string; marked: boolean }) {
  const total = hex.length / 2;
  const bytes = hex.slice(0, MAX_SHOWN_BYTES * 2).match(/../g) ?? [];
  const body = (from: number, to: number) =>
    bytes
      .slice(from, to)
      .map((byte, index) => byte + ((from + index + 1) % BYTES_PER_LINE === 0 ? "\n" : " "))
      .join("");
  return (
    <div className="inspect-section">
      <div className="row">
        <h3>{t("inspector.payload")}</h3>
        <span className="tiny mono">{total} B</span>
      </div>
      <div className="hex" data-testid="payload">
        {marked ? (
          <>
            <b>{bytes[0]}</b> {body(1, total - 1)}
            <b>{bytes[total - 1]}</b>
          </>
        ) : (
          body(0, bytes.length)
        )}
      </div>
      {total > bytes.length && (
        <div className="tiny">
          {t("inspector.truncated", { shown: count(bytes.length), total: count(total) })}
        </div>
      )}
    </div>
  );
}

function Findings({ packet }: { packet: ObservedPacket }) {
  const { d1, d1Error, flow } = packet;
  const gaps = useView().latest?.metrics.streams.find(
    ({ key }) => d1 && streamId(key) === streamId({ ...flow, cameraId: d1.cameraId }),
  )?.gapEstimate;

  const findings: { icon: IconName; tone: string; text: string }[] = [];
  if (d1) {
    findings.push({ icon: "check", tone: "ok", text: t("finding.valid") });
  } else if (packetKind(packet) === "OTHER") {
    findings.push({ icon: "info", tone: "other", text: t("finding.other") });
  } else if (d1Error?.code === "CHECKSUM_MISMATCH") {
    const text = t("finding.checksum", {
      actual: hexByte(d1Error.actual),
      expected: hexByte(d1Error.expected),
    });
    findings.push({ icon: "alert", tone: "bad", text });
  } else {
    const text = t("finding.length", { count: payloadLength(packet) });
    findings.push({ icon: "alert", tone: "bad", text });
  }
  if (gaps && gaps.longIntervals > 0) {
    const text = t("finding.gaps", {
      intervals: count(gaps.longIntervals),
      slots: count(gaps.unfilledSlots),
    });
    findings.push({ icon: "info", tone: "warn", text });
  }
  if (flow.dst.address === null) {
    findings.push({ icon: "info", tone: "other", text: t("finding.destination") });
  }
  findings.push({ icon: "alert", tone: "warn", text: t("finding.receipt") });

  return (
    <div className="inspect-section">
      <h3>{t("inspector.findings")}</h3>
      {findings.map(({ icon, tone, text }) => (
        <div className="diagnosis" key={text}>
          <Icon name={icon} className={tone} />
          <span>{text}</span>
        </div>
      ))}
    </div>
  );
}
