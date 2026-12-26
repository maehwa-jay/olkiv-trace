import { useDiagnostics } from "../lib/diagnostics";
import { errorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
import { fileSize, useRecordings } from "../lib/recordings";
import { Icon } from "./Icon";
import { kindText } from "./SessionsView";

/** What can be done with the selected file. The file itself is never changed. */
export function RecordingInspector({ onOpenDiagnosis }: { onOpenDiagnosis: () => void }) {
  const { list, selected, exporting, exported, exportSelected, reveal } = useRecordings();
  const { opening, openError, openSaved } = useDiagnostics();
  const entry = list?.files.find(({ file }) => file === selected);
  if (!list || !entry) {
    return (
      <aside className="inspector" aria-label={t("recordingInspector.title")}>
        <div className="inspect-head">
          <h2>{t("recordingInspector.title")}</h2>
        </div>
        <div className="inspect-section tiny">{t("recordingInspector.empty")}</div>
      </aside>
    );
  }
  const { file, kind, bytes, active, diagnosis } = entry;
  const skipped = Object.values(exported?.skippedFrames ?? {}).reduce((sum, n) => sum + n, 0);
  return (
    <aside className="inspector" aria-label={t("recordingInspector.title")}>
      <div className="inspect-head">
        <h2>{t("recordingInspector.title")}</h2>
        <p className="tiny mono filename">{file}</p>
      </div>
      <div className="inspect-section">
        <h3>{t("recordingInspector.details")}</h3>
        <dl className="kv">
          <div>
            <dt>{t("sessions.kind")}</dt>
            <dd>{kindText(entry)}</dd>
          </div>
          <div>
            <dt>{t("sessions.size")}</dt>
            <dd>{fileSize(bytes)}</dd>
          </div>
        </dl>
        <p className="tiny">{t(diagnosis ? "fileKind.DIAGNOSIS.note" : `fileKind.${kind}.note`)}</p>
      </div>
      {diagnosis && (
        <div className="inspect-section">
          <h3>{t("recordingInspector.diagnosis")}</h3>
          <div className="actions">
            <button
              type="button"
              className="toolbtn primary"
              disabled={opening}
              onClick={() => {
                void openSaved(file).then((opened) => opened && onOpenDiagnosis());
              }}
            >
              {t("recordingInspector.openDiagnosis")}
            </button>
          </div>
          {openError && (
            <p className="tiny warn" role="alert">
              {errorText(openError)}
            </p>
          )}
        </div>
      )}
      {(kind === "PCAP" || kind === "PAYLOADS") && (
        <div className="inspect-section">
          <h3>{t("recordingInspector.export")}</h3>
          <div className="actions">
            {(["CSV", "JSON"] as const).map((format) => (
              <button
                key={format}
                type="button"
                className="toolbtn"
                disabled={active || exporting}
                onClick={() => void exportSelected(format)}
              >
                <Icon name="download" />
                {t(format === "CSV" ? "recordingInspector.csv" : "recordingInspector.json")}
              </button>
            ))}
          </div>
          {active && <p className="tiny">{t("recordingInspector.active")}</p>}
          {exporting && <p className="tiny">{t("recordingInspector.busy")}</p>}
          {exported && (
            <p className={`tiny ${exported.incomplete ? "warn" : ""}`} data-testid="exported">
              {t("recordingInspector.done", {
                file: exported.file,
                count: count(exported.packets),
              })}{" "}
              {skipped > 0 && t("recordingInspector.skipped", { count: count(skipped) })}{" "}
              {exported.incomplete && t("recordingInspector.incomplete")}
            </p>
          )}
        </div>
      )}
      <div className="inspect-section">
        <h3>{t("recordingInspector.location")}</h3>
        <p className="tiny mono filename">{list.folder}</p>
        <div className="actions">
          <button type="button" className="toolbtn" onClick={() => void reveal()}>
            {t("recordingInspector.reveal")}
          </button>
        </div>
        <p className="tiny">{t("recordingInspector.privacy")}</p>
      </div>
    </aside>
  );
}
