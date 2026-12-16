import { useCapture, useView } from "../lib/capture";
import type { InspectorTab } from "../lib/capture";
import type { D1Frame, ObservedPacket } from "../lib/contracts";
import { isTestSignal, useGenerator } from "../lib/generator";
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
import { HealthInspector } from "./HealthInspector";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";
import { LiveInspector } from "./LiveInspector";
import { Pose } from "./Pose";

const MAX_SHOWN_BYTES = 1024;
const BYTES_PER_LINE = 10;
const hexByte = (value: number) => value.toString(16).toUpperCase().padStart(2, "0");

const tabs: InspectorTab[] = ["LIVE", "PACKET", "HEALTH"];

/**
 * Shows the live position, the selected packet or the state of the capture, whatever
 * arrives or leaves the table meanwhile.
 */
export function Inspector() {
  const { selected, inspector, showInspector } = useCapture();
  return (
    <aside className="inspector" aria-label={t("inspector.region")}>
      <div className="inspector-tabs" role="tablist" aria-label={t("inspector.tabs")}>
        <div className="segment">
          {tabs.map((tab) => (
            <button
              key={tab}
              type="button"
              role="tab"
              aria-selected={tab === inspector}
              className={tab === inspector ? "on" : ""}
              onClick={() => showInspector(tab)}
            >
              {t(`inspector.tab.${tab}`)}
            </button>
          ))}
        </div>
      </div>
      {inspector === "LIVE" ? (
        <LiveInspector />
      ) : inspector === "HEALTH" ? (
        <HealthInspector />
      ) : selected ? (
        <Details packet={selected} />
      ) : (
        <div className="inspect-section tiny">{t("inspector.empty")}</div>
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
  return (
    <div className="inspect-section" data-testid="transform">
      <div className="row">
        <h3>{t("inspector.transform")}</h3>
        <span className="tiny">{cameraLabel(frame.cameraId)}</span>
      </div>
      <Pose frame={frame} />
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

  const test = useGenerator((state) => isTestSignal(state.runs, flow.src, packet.unixMicros));

  const findings: { icon: IconName; tone: string; text: string }[] = [];
  if (test) findings.push({ icon: "alert", tone: "warn", text: t("testSignal.packet") });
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
  if (d1 && !test) findings.push({ icon: "info", tone: "other", text: t("testSignal.origin") });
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
