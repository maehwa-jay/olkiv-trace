import type { FormEvent } from "react";
import { adapterLabel } from "../lib/adapters";
import { useCapture } from "../lib/capture";
import type { PingReport, PortResult, TcpReport } from "../lib/contracts";
import { reachErrorText, scanErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { findById, isScanning, useNetwork } from "../lib/network";
import { clockTime, count } from "../lib/packets";
import { pingCounts, runningReach, useReach } from "../lib/reach";
import type { PendingReach, ReachKind } from "../lib/reach";
import { Approval } from "./Approval";
import { stateTone } from "./Discovery";
import { PingChart } from "./PingChart";

/** Continuous ping and TCP port check of one device. Only the approval sends anything. */
export function ReachPanel() {
  const { selected, target, edit, report } = useNetwork();
  const { ports, pending, busy, latest, ping, tcp, error, editPorts, check } = useReach();
  const nics = useCapture((state) => state.nics);
  const adapter = findById(nics?.adapters, selected);
  const ready = adapter !== null && adapter.present && adapter.bsdName !== null;
  const running = runningReach({ ping, tcp }) !== null || isScanning({ report });
  const blocked = !ready || busy !== null || running;
  const start = (kind: ReachKind) => {
    if (!blocked) void check(kind);
  };
  const results = [
    ping && <PingResults key="PING" report={ping} />,
    tcp && <TcpResults key="TCP" report={tcp} />,
  ];

  return (
    <div className="panelbody reach" role="tabpanel" aria-label={t("reach.title")}>
      <div className="probe-forms">
        <form
          onSubmit={(event: FormEvent) => {
            event.preventDefault();
            start("PING");
          }}
        >
          <label>
            {t("reach.target")}
            <input
              className="control mono"
              placeholder={t("discovery.targetPlaceholder")}
              spellCheck={false}
              value={target}
              onChange={(event) => edit({ target: event.target.value })}
            />
          </label>
          <button type="submit" className="toolbtn" disabled={blocked}>
            {t("reach.checkPing")}
          </button>
        </form>
        <form
          onSubmit={(event: FormEvent) => {
            event.preventDefault();
            start("TCP");
          }}
        >
          <label>
            {t("reach.ports")}
            <input
              className="control mono"
              placeholder={t("reach.portsPlaceholder")}
              spellCheck={false}
              value={ports}
              onChange={(event) => editPorts(event.target.value)}
            />
          </label>
          <button type="submit" className="toolbtn" disabled={blocked}>
            {t("reach.checkTcp")}
          </button>
        </form>
      </div>
      <div className="tiny probe-hint">
        {ready
          ? t("reach.via", { adapter: adapterLabel(adapter) })
          : t(selected ? "discovery.absent" : "discovery.choose")}
      </div>
      {error && (
        <div className="notice bad" role="alert">
          {reachErrorText(error)}
        </div>
      )}
      {pending && <ReachApproval key={pending.offer.token} pending={pending} />}
      {latest === "TCP" ? results.reverse() : results}
      {!ping && !tcp && !pending && <div className="empty">{t("reach.idle")}</div>}
    </div>
  );
}

function ReachApproval({ pending }: { pending: PendingReach }) {
  const { approve, discard } = useReach();
  const { kind, offer, expiresAt } = pending;
  return (
    <Approval
      expiresAt={expiresAt}
      action={
        kind === "PING"
          ? t("reach.approvePing", { address: offer.address })
          : t("reach.approveTcp", { count: offer.ports.length })
      }
      onApprove={() => void approve()}
      onDiscard={discard}
    >
      <dl className="kv" data-testid="approval-target">
        <div>
          <dt>{t("approval.adapter")}</dt>
          <dd>{offer.interface}</dd>
        </div>
        <div>
          <dt>{t("reach.address")}</dt>
          <dd>{offer.address}</dd>
        </div>
        {kind === "TCP" && (
          <div>
            <dt>{t("reach.portList")}</dt>
            <dd>{offer.ports.join(", ")}</dd>
          </div>
        )}
      </dl>
      <p className="tiny">{t(kind === "PING" ? "reach.pingNote" : "reach.tcpNote")}</p>
      {kind === "TCP" && <p className="tiny warn">{t("reach.tcpWarning")}</p>}
    </Approval>
  );
}

function ResultsHead({ kind, report }: { kind: ReachKind; report: PingReport | TcpReport }) {
  const { busy, cancel } = useReach();
  return (
    <>
      <div className="results-head">
        <strong>{t(kind === "PING" ? "ping.title" : "tcp.title")}</strong>
        <span className={`pill ${stateTone[report.state]}`} data-testid="reach-state">
          <i className="dot" />{" "}
          {t(report.state === "RUNNING" ? "reach.RUNNING" : `scan.${report.state}`)}
        </span>
        <span className="mono">
          {report.address} · {report.interface}
        </span>
        <div className="spacer" />
        {report.state === "RUNNING" && (
          <button
            type="button"
            className="toolbtn"
            disabled={busy !== null}
            onClick={() => void cancel()}
          >
            {t(kind === "PING" ? "reach.stopPing" : "reach.cancelTcp")}
          </button>
        )}
      </div>
      {report.state === "FAILED" && (
        <div className="notice bad">
          {t("reach.stopped", { reason: scanErrorText(report.error) })}
        </div>
      )}
    </>
  );
}

const milliseconds = (value: number | undefined) =>
  value === undefined ? "—" : `≤ ${value.toFixed(2)} ms`;

function PingResults({ report }: { report: PingReport }) {
  const { samples, rtt } = report;
  const { noReply, notSent } = pingCounts(samples);
  const failed = samples.findLast((sample) => sample.status === "SEND_FAILED");
  const values = [
    ["sent", count(report.sent)],
    ["replied", count(report.replied)],
    ["noReply", count(noReply)],
    ["notSent", count(notSent)],
    ["min", milliseconds(rtt?.minMs)],
    ["avg", milliseconds(rtt?.avgMs)],
    ["max", milliseconds(rtt?.maxMs)],
  ] as const;
  return (
    <section className="results" aria-label={t("ping.title")}>
      <ResultsHead kind="PING" report={report} />
      <dl className="ping-values">
        {values.map(([name, value]) => (
          <div key={name} data-value={name}>
            <dt>
              {name === "noReply" && <i className="mark no-reply" />}
              {name === "notSent" && <i className="mark not-sent" />}
              {t(`ping.${name}`)}
            </dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <div className="chart-title">{t("ping.chart")} (ms)</div>
      <PingChart samples={samples} />
      {failed && (
        <p className="tiny warn">{t("ping.sendFailed", { os: failed.osError ?? t("unknown") })}</p>
      )}
      <p className="tiny">{t("ping.note")}</p>
    </section>
  );
}

const portTag = {
  OPEN: "",
  REFUSED: "other",
  TIMED_OUT: "unknown",
  UNREACHABLE: "bad",
  FAILED: "bad",
  NOT_CHECKED: "unknown",
};

function evidence(result: PortResult): string {
  const os = "osError" in result ? (result.osError ?? t("unknown")) : "";
  return t(`portEvidence.${result.status}`, { os });
}

function TcpResults({ report }: { report: TcpReport }) {
  return (
    <section className="results" aria-label={t("tcp.title")}>
      <ResultsHead kind="TCP" report={report} />
      <table className="packets">
        <thead>
          <tr>
            <th className="tcp-port">{t("tcp.port")}</th>
            <th>{t("tcp.result")}</th>
            <th className="probe-time">{t("tcp.time")}</th>
          </tr>
        </thead>
        <tbody>
          {report.ports.map((port) => {
            const result = report.results.find((result) => result.port === port);
            return (
              <tr key={port} data-port={port}>
                <td>{port}</td>
                <td>
                  {result ? (
                    <>
                      <span className={`cell-tag ${portTag[result.status]}`}>
                        {t(`portStatus.${result.status}`)}
                      </span>{" "}
                      <span className="evidence">{evidence(result)}</span>
                    </>
                  ) : (
                    t("tcp.waiting")
                  )}
                </td>
                <td>{result ? clockTime(result.unixMicros) : "—"}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="tiny">{t("tcp.note")}</p>
    </section>
  );
}
