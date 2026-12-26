import { useEffect } from "react";
import { useCapture } from "../lib/capture";
import type { EventLog, SavedDiagnosis, StageReport, StageStatus } from "../lib/contracts";
import { currentStatements, shownDiagnosis, useDiagnostics } from "../lib/diagnostics";
import type { BottomTab } from "../lib/diagnostics";
import { evidenceText } from "../lib/evidence";
import { errorText } from "../lib/errors";
import { eventKinds, kindOf, useEvents } from "../lib/events";
import type { EventKind } from "../lib/events";
import { eventText } from "../lib/eventText";
import { t } from "../lib/i18n";
import { when } from "../lib/recordings";
import { Icon } from "./Icon";
import { NicsNotice } from "./Notices";
import { PointSelect } from "./PointSelect";

const REFRESH_MS = 1000;

const columns = ["number", "stage", "result", "certainty", "evidence"] as const;

export const statusTag: Record<StageStatus, string> = {
  CONFIRMED: "",
  FAILED: "bad",
  UNKNOWN: "unknown",
};

export function DiagnosticsView() {
  const { diagnosis, error, refresh, saving, saved, saveError, save, viewing, closeSaved } =
    useDiagnostics();
  const shown = shownDiagnosis({ viewing, diagnosis });
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  let focus = "—";
  if (shown) {
    focus = shown.focus ? t(`stage.${shown.focus}`) : t("diagnostics.done");
  }
  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("diagnostics.eyebrow")}</div>
          <h1>{t("diagnostics.title")}</h1>
          <div className="description">{t("diagnostics.description")}</div>
        </div>
        <div className="actions heading-actions">
          {viewing ? (
            <button type="button" className="toolbtn" onClick={closeSaved}>
              {t("savedDiagnosis.close")}
            </button>
          ) : (
            <button
              type="button"
              className="toolbtn"
              disabled={!diagnosis || saving}
              onClick={() => void save()}
            >
              <Icon name="download" />
              {t("diagnostics.save")}
            </button>
          )}
        </div>
        <div className="heading-meta">
          {t("diagnostics.focus")}
          <strong data-testid="focus">{focus}</strong>
        </div>
      </div>
      {viewing && (
        <div className="notice" role="status" data-testid="viewing-saved">
          {t("savedDiagnosis.viewing", {
            file: viewing.file,
            time: when(viewing.unixMicros / 1000),
            version: viewing.appVersion,
          })}
        </div>
      )}
      {!viewing && <NicsNotice />}
      {!viewing && error && (
        <div className="notice bad" role="alert">
          {t("diagnostics.failed", { reason: errorText(error) })}
        </div>
      )}
      {saveError && (
        <div className="notice bad" role="alert">
          {t("diagnostics.saveFailed", { reason: errorText(saveError) })}
        </div>
      )}
      {saved && (
        <div className="notice" role="status">
          {t("diagnostics.saved", { file: saved })}
        </div>
      )}
      <section className="tablepanel stages" aria-label={t("diagnostics.stages")}>
        <div className="table-scroll">
          <table className="packets">
            <thead>
              <tr>
                {columns.map((column) => (
                  <th key={column} className={`stage-${column}`}>
                    {t(`diagnostics.${column}`)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown?.stages.map((report, index) => (
                <Row key={report.stage} number={index + 1} report={report} />
              ))}
            </tbody>
          </table>
          {!shown && !error && <div className="empty">{t("diagnostics.reading")}</div>}
        </div>
      </section>
      <BottomPanel saved={viewing} />
    </>
  );
}

function Row({ number, report }: { number: number; report: StageReport }) {
  const { stage, status, certainty, evidence } = report;
  const selected = useDiagnostics(
    (state) => (state.selected ?? shownDiagnosis(state)?.focus) === stage,
  );
  const select = useDiagnostics((state) => state.select);
  return (
    <tr
      className={selected ? "selected" : ""}
      data-stage={stage}
      data-result={status}
      onClick={() => select(stage)}
    >
      <td>{number}</td>
      <td>
        {/* For the keyboard. Its click also reaches the row. */}
        <button type="button" className="rowbtn" aria-pressed={selected}>
          <b>{t(`stage.${stage}`)}</b>
        </button>
      </td>
      <td>
        <span className={`cell-tag ${statusTag[status]}`}>{t(`stageStatus.${stage}.${status}`)}</span>
      </td>
      <td>{t(`certainty.${certainty}`)}</td>
      <td>{evidenceText(evidence[0]!)}</td>
    </tr>
  );
}

function Statements() {
  const { point, application, answer } = useDiagnostics();
  const { run, draft } = useCapture();
  const stated = currentStatements({ point, application }, { run, draft });
  const provider = run?.request.source.provider ?? draft.provider;
  const reacts = stated.application?.reacts;
  return (
    <div className="panelbody">
      <div className="statement-fields">
          <PointSelect />
          <div role="group" aria-label={t("diagnostics.application")}>
            {t("diagnostics.application")}
            <div className="actions">
              <button
                type="button"
                className="toolbtn"
                aria-pressed={reacts === true}
                onClick={() => void answer(true)}
              >
                {t("diagnostics.reacts")}
              </button>
              <button
                type="button"
                className="toolbtn"
                aria-pressed={reacts === false}
                onClick={() => void answer(false)}
              >
                {t("diagnostics.doesNotReact")}
              </button>
              {reacts !== undefined && (
                <button type="button" className="toolbtn" onClick={() => void answer(null)}>
                  {t("diagnostics.withdraw")}
                </button>
              )}
            </div>
            <span>{t("diagnostics.applicationNote")}</span>
          </div>
        </div>
        <div className="visibility" data-testid="visibility">
          <strong>{t("diagnostics.visibility")}</strong>
          <p>{t(`visibility.${provider}`)}</p>
          <p>{t("visibility.options")}</p>
        </div>
    </div>
  );
}

/** What the operator had stated when the diagnosis was saved. Nothing can be changed here. */
function SavedStatements({ saved }: { saved: SavedDiagnosis }) {
  const { capturePoint, application, target, adapter } = saved.observations;
  const values: [string, string][] = [
    [t("savedDiagnosis.adapter"), adapter?.name ?? t("savedDiagnosis.none")],
    [t("savedDiagnosis.target"), target ?? t("savedDiagnosis.none")],
    [
      t("diagnostics.point"),
      capturePoint ? t(`point.${capturePoint}`) : t("diagnostics.pointNotStated"),
    ],
    [
      t("diagnostics.application"),
      application
        ? `${t(application.reacts ? "diagnostics.reacts" : "diagnostics.doesNotReact")} · ${when(application.unixMillis)}`
        : t("savedDiagnosis.notAnswered"),
    ],
  ];
  return (
      <div className="panelbody">
        <dl className="kv" data-testid="saved-statements">
          {values.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
        <p className="tiny">{t("savedDiagnosis.note")}</p>
      </div>
  );
}


const kindTone: Record<EventKind, string> = {
  CONNECTION: "other",
  RECEPTION: "",
  REPLY: "other",
  ERROR: "bad",
};

/** What the operator states, or stated, beside the event log of now or of the saved file. */
function BottomPanel({ saved }: { saved: SavedDiagnosis | null }) {
  const tab = useDiagnostics((state) => state.bottomTab);
  const setTab = useDiagnostics((state) => state.showTab);
  const entries = useEvents((state) => state.entries);
  const dropped = useEvents((state) => state.dropped);
  const log: EventLog | null = saved ? saved.events : { entries, dropped };
  const info = t(saved ? "savedDiagnosis.statements" : "diagnostics.statements");
  const tabs: [BottomTab, string][] = [
    ["INFO", info],
    ["EVENTS", `${t("events.title")} ${log?.entries.length ?? 0}`],
  ];
  return (
    <section
      className="chartpanel statements"
      aria-label={tab === "INFO" ? info : t("events.title")}
    >
      <div className="panelhead">
        <div className="tabs" role="tablist">
          {tabs.map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={id === tab}
              className={id === tab ? "on" : ""}
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </div>
      </div>
      {tab === "EVENTS" && <EventsBody log={log} live={!saved} />}
      {tab === "INFO" && (saved ? <SavedStatements saved={saved} /> : <Statements />)}
    </section>
  );
}

export const eventTime = (unixMillis: number) => {
  const date = new Date(unixMillis);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
};

function EventsBody({ log, live }: { log: EventLog | null; live: boolean }) {
  const { shown, toggle, clear } = useEvents();
  if (!log) {
    return (
      <div className="panelbody">
        <p className="tiny" data-testid="events-missing">
          {t("events.notSaved")}
        </p>
      </div>
    );
  }
  const counts = Object.fromEntries(eventKinds.map((kind) => [kind, 0])) as Record<
    EventKind,
    number
  >;
  for (const { event } of log.entries) counts[kindOf[event.code]] += 1;
  const rows = log.entries
    .map((entry, index) => ({ ...entry, index }))
    .filter(({ event }) => shown.includes(kindOf[event.code]))
    .reverse();
  let empty: "events.none" | "events.noneSaved" | "events.filteredOut" = "events.filteredOut";
  if (log.entries.length === 0) empty = live ? "events.none" : "events.noneSaved";
  return (
    <div className="panelbody events">
      <div className="actions event-filters" role="group" aria-label={t("events.filter")}>
        {eventKinds.map((kind) => (
          <button
            key={kind}
            type="button"
            className="toolbtn"
            aria-pressed={shown.includes(kind)}
            onClick={() => toggle(kind)}
          >
            {t(`eventKind.${kind}`)} {counts[kind]}
          </button>
        ))}
        <div className="spacer" />
        {live && (
          <button
            type="button"
            className="toolbtn"
            disabled={log.entries.length === 0}
            onClick={clear}
          >
            {t("events.clear")}
          </button>
        )}
      </div>
      {log.dropped > 0 && (
        <p className="tiny warn" data-testid="events-dropped">
          {t("events.dropped", { count: log.dropped })}
        </p>
      )}
      <div className="table-scroll event-list">
        {rows.length > 0 ? (
          <table className="packets">
            <thead>
              <tr>
                <th className="event-time">{t("events.time")}</th>
                <th className="event-kind">{t("events.kind")}</th>
                <th>{t("events.text")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(({ unixMillis, event, index }) => {
                const kind = kindOf[event.code];
                return (
                  <tr key={index} data-code={event.code} data-kind={kind}>
                    <td className="mono" title={when(unixMillis)}>
                      {eventTime(unixMillis)}
                    </td>
                    <td>
                      <span className={`cell-tag ${kindTone[kind]}`}>
                        {t(`eventKind.${kind}`)}
                      </span>
                    </td>
                    <td>{eventText(event)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        ) : (
          <div className="empty">{t(empty)}</div>
        )}
      </div>
      <p className="tiny">{t(live ? "events.note" : "events.savedNote")}</p>
    </div>
  );
}

