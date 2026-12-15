import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { addressRuns, adapterLabel, byAddress } from "../lib/adapters";
import { useCapture } from "../lib/capture";
import type { ArpEvidence, ProbeResult, ScanReport } from "../lib/contracts";
import { scanErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { findById, isScanning, useNetwork } from "../lib/network";
import type { PendingOffer, ScanKind } from "../lib/network";
import { clockTime, count } from "../lib/packets";
import { useProfiles } from "../lib/profiles";

/** Ping and scan: check, approve, then probe. Only the approval sends anything. */
export function Discovery() {
  const { selected, target, range, pending, busy, report, error, edit, check } = useNetwork();
  const nics = useCapture((state) => state.nics);
  const adapter = findById(nics?.adapters, selected);
  const ready = adapter !== null && adapter.present && adapter.bsdName !== null;
  const blocked = !ready || busy !== null || isScanning({ report });
  const submit = (kind: ScanKind) => (event: FormEvent) => {
    event.preventDefault();
    if (!blocked) void check(kind);
  };

  return (
    <div className="panelbody" role="tabpanel" aria-label={t("discovery.title")}>
      <div className="probe-forms">
        <form onSubmit={submit("PING")}>
          <label>
            {t("discovery.target")}
            <input
              className="control mono"
              placeholder={t("discovery.targetPlaceholder")}
              spellCheck={false}
              value={target}
              onChange={(event) => edit({ target: event.target.value })}
            />
          </label>
          <button type="submit" className="toolbtn" disabled={blocked}>
            {t("discovery.checkPing")}
          </button>
        </form>
        <form onSubmit={submit("SCAN")}>
          <label>
            {t("discovery.range")}
            <input
              className="control mono"
              placeholder={t("discovery.rangePlaceholder")}
              spellCheck={false}
              value={range}
              onChange={(event) => edit({ range: event.target.value })}
            />
          </label>
          <button type="submit" className="toolbtn" disabled={blocked}>
            {t("discovery.checkScan")}
          </button>
        </form>
      </div>
      <div className="tiny probe-hint">
        {ready ? (
          <>
            {t("discovery.via", { adapter: adapterLabel(adapter) })}
            {adapter.ipv4
              .filter(({ prefix }) => prefix !== null)
              .map(({ address, prefix }) => (
                <button
                  key={address}
                  type="button"
                  className="chip mono"
                  title={t("discovery.useSubnet")}
                  onClick={() => edit({ range: `${address}/${prefix}` })}
                >
                  {address}/{prefix}
                </button>
              ))}
          </>
        ) : (
          t(selected ? "discovery.absent" : "discovery.choose")
        )}
      </div>
      {error && (
        <div className="notice bad" role="alert">
          {scanErrorText(error)}
        </div>
      )}
      {pending && <Approval key={pending.offer.token} pending={pending} />}
      {report ? (
        <Results report={report} />
      ) : (
        !pending && <div className="empty">{t("discovery.idle")}</div>
      )}
    </div>
  );
}

function Approval({ pending }: { pending: PendingOffer }) {
  const { approve, discard } = useNetwork();
  const { offer, kind, expiresAt } = pending;
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(timer);
  }, []);
  const seconds = Math.max(Math.ceil((expiresAt - now) / 1000), 0);
  const total = count(offer.addresses.length);

  return (
    <div className="approval" role="group" aria-label={t("approval.title")}>
      <strong>{t("approval.title")}</strong>
      <dl className="kv">
        <div>
          <dt>{t("approval.adapter")}</dt>
          <dd>{offer.interface}</dd>
        </div>
        <div>
          <dt>{t("approval.addresses", { count: total })}</dt>
          <dd data-testid="approval-addresses">{addressRuns(offer.addresses).join(", ")}</dd>
        </div>
        {offer.excluded.length > 0 && (
          <div>
            <dt>{t("approval.excluded")}</dt>
            <dd>{addressRuns(offer.excluded).join(", ")}</dd>
          </div>
        )}
      </dl>
      <p className="tiny">{t("approval.note")}</p>
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={seconds === 0}
          onClick={() => void approve()}
        >
          {kind === "PING"
            ? t("approval.ping", { address: offer.addresses[0] ?? "" })
            : t("approval.scan", { count: total })}
        </button>
        <button type="button" className="toolbtn" onClick={discard}>
          {t("approval.discard")}
        </button>
        <span className={`tiny ${seconds === 0 ? "warn" : ""}`}>
          {seconds === 0 ? t("approval.expired") : t("approval.expires", { seconds })}
        </span>
      </div>
    </div>
  );
}

const columns = ["address", "alias", "result", "rtt", "arp", "time"] as const;
const rank = { REPLIED: 0, ARP_ONLY: 1, UNKNOWN: 2 };
const tagClass = { REPLIED: "", ARP_ONLY: "other", UNKNOWN: "unknown" };
const stateTone = { RUNNING: "ok", COMPLETED: "neutral", CANCELLED: "warn", FAILED: "bad" };

function Results({ report }: { report: ScanReport }) {
  const { busy, cancel } = useNetwork();
  const aliases = useProfiles((state) => state.loaded?.profile.aliases) ?? [];
  const { results } = report;
  const number = (status: ProbeResult["status"]) =>
    count(results.filter((result) => result.status === status).length);
  // Answers first, so they are not lost between hundreds of silent addresses.
  const rows = [...results].sort(
    (a, b) => rank[a.status] - rank[b.status] || byAddress(a.address, b.address),
  );

  return (
    <div className="results" data-testid="results">
      <div className="results-head">
        <span className={`pill ${stateTone[report.state]}`} data-testid="scan-state">
          <i className="dot" /> {t(`scan.${report.state}`)}
        </span>
        <span className="mono">{report.interface}</span>
        <span>
          {t("scan.progress", { done: count(results.length), total: count(report.targetCount) })}
          {" · "}
          {t("scan.summary", {
            replied: number("REPLIED"),
            arp: number("ARP_ONLY"),
            unknown: number("UNKNOWN"),
          })}
        </span>
        <div className="spacer" />
        {report.state === "RUNNING" && (
          <button
            type="button"
            className="toolbtn"
            disabled={busy !== null}
            onClick={() => void cancel()}
          >
            {t("scan.cancel")}
          </button>
        )}
      </div>
      {report.state === "FAILED" && (
        <div className="notice bad">{t("scan.stopped", { reason: scanErrorText(report.error) })}</div>
      )}
      <table className="packets">
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column} className={`probe-${column}`}>
                {t(`results.${column}`)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((result) => (
            <Row
              key={result.address}
              result={result}
              alias={aliases.find(({ address }) => address === result.address)?.name}
            />
          ))}
        </tbody>
      </table>
      <p className="tiny">{t("results.note")}</p>
    </div>
  );
}

function reasonText(result: ProbeResult): string {
  if (result.status !== "UNKNOWN") return t(`evidence.${result.status}`);
  const { reason } = result;
  return reason.code === "SEND_FAILED"
    ? t("evidence.SEND_FAILED", { os: reason.osError ?? t("unknown") })
    : t(`evidence.${reason.code}`);
}

function arpText(arp: ArpEvidence): string {
  if (arp.state !== "PRESENT") return t(`arp.${arp.state}`);
  const age = arp.cached === null ? "arp.ageUnknown" : arp.cached ? "arp.cached" : "arp.new";
  return `${arp.mac} · ${t(age)}`;
}

function Row({ result, alias }: { result: ProbeResult; alias: string | undefined }) {
  const { address, status, arp, unixMicros } = result;
  const reason = reasonText(result);
  return (
    <tr data-address={address}>
      <td>{address}</td>
      <td title={alias}>{alias ?? "—"}</td>
      <td title={reason}>
        <span className={`cell-tag ${tagClass[status]}`}>{t(`result.${status}`)}</span>{" "}
        <span className="evidence">{reason}</span>
      </td>
      <td>{status === "REPLIED" ? `≤ ${result.rttMs.toFixed(2)} ms` : "—"}</td>
      <td title={arpText(arp)}>{arpText(arp)}</td>
      <td>{clockTime(unixMicros)}</td>
    </tr>
  );
}
