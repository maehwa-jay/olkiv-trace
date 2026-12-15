import { useEffect } from "react";
import { useCapture } from "../lib/capture";
import type { CapturePoint, StageReport, StageStatus } from "../lib/contracts";
import { currentStatements, useDiagnostics } from "../lib/diagnostics";
import { evidenceText } from "../lib/evidence";
import { errorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { Icon } from "./Icon";
import { NicsNotice } from "./Notices";

const REFRESH_MS = 1000;

const columns = ["number", "stage", "result", "certainty", "evidence"] as const;
const points: CapturePoint[] = ["SWITCH_PORT", "MIRROR_PORT", "TAP", "SENDER_HOST", "RECEIVER_HOST"];

export const statusTag: Record<StageStatus, string> = {
  CONFIRMED: "",
  FAILED: "bad",
  UNKNOWN: "unknown",
};

export function DiagnosticsView() {
  const { diagnosis, error, refresh, saving, saved, saveError, save } = useDiagnostics();
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  let focus = "—";
  if (diagnosis) {
    focus = diagnosis.focus ? t(`stage.${diagnosis.focus}`) : t("diagnostics.done");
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
          <button
            type="button"
            className="toolbtn"
            disabled={!diagnosis || saving}
            onClick={() => void save()}
          >
            <Icon name="download" />
            {t("diagnostics.save")}
          </button>
        </div>
        <div className="heading-meta">
          {t("diagnostics.focus")}
          <strong data-testid="focus">{focus}</strong>
        </div>
      </div>
      <NicsNotice />
      {error && (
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
              {diagnosis?.stages.map((report, index) => (
                <Row key={report.stage} number={index + 1} report={report} />
              ))}
            </tbody>
          </table>
          {!diagnosis && !error && <div className="empty">{t("diagnostics.reading")}</div>}
        </div>
      </section>
      <Statements />
    </>
  );
}

function Row({ number, report }: { number: number; report: StageReport }) {
  const { stage, status, certainty, evidence } = report;
  const selected = useDiagnostics(
    (state) => (state.selected ?? state.diagnosis?.focus) === stage,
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
  const { point, application, statePoint, answer } = useDiagnostics();
  const { run, draft } = useCapture();
  const stated = currentStatements({ point, application }, { run, draft });
  const provider = run?.request.source.provider ?? draft.provider;
  const reacts = stated.application?.reacts;
  return (
    <section className="chartpanel statements" aria-label={t("diagnostics.statements")}>
      <div className="panelhead">
        <strong>{t("diagnostics.statements")}</strong>
      </div>
      <div className="panelbody">
        <div className="statement-fields">
          <label>
            {t("diagnostics.point")}
            <select
              className="control"
              value={stated.point ?? ""}
              onChange={(event) => void statePoint((event.target.value || null) as CapturePoint | null)}
            >
              <option value="">{t("diagnostics.pointNotStated")}</option>
              {points.map((value) => (
                <option key={value} value={value}>
                  {t(`point.${value}`)}
                </option>
              ))}
            </select>
            <span>{t("diagnostics.pointNote")}</span>
          </label>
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
    </section>
  );
}
