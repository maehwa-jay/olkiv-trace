import { useEffect } from "react";
import { useCapture } from "../lib/capture";
import type { FolderEntry } from "../lib/contracts";
import { errorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { SIZE_LIMITS, fileSize, useRecordings, when } from "../lib/recordings";
import { RecordingNotice } from "./Notices";

const columns = ["file", "kind", "size", "modified", "state"] as const;

export function SessionsView() {
  const { list, listError, label, maxBytes, refresh, setLabel, setLimit } = useRecordings();
  const recording = useCapture((state) => state.live.latest?.recording);
  // Again when a recording starts or ends.
  const key = recording ? `${recording.file} ${recording.state}` : "";
  useEffect(() => void refresh(), [refresh, key]);

  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("sessions.eyebrow")}</div>
          <h1>{t("sessions.title")}</h1>
          <div className="description">{t("sessions.description")}</div>
        </div>
        <div className="heading-meta">
          {t("sessions.files")}
          <strong>{list?.files.length ?? "—"}</strong>
        </div>
      </div>
      <RecordingNotice />
      {listError && (
        <div className="notice bad" role="alert">
          {errorText(listError)}
        </div>
      )}
      <section className="chartpanel" aria-label={t("sessions.settings")}>
        <div className="panelhead">
          <strong>{t("sessions.settings")}</strong>
        </div>
        <div className="panelbody">
          <div className="fields">
            <label>
              {t("sessions.label")}
              <input
                className="control"
                placeholder={t("sessions.labelPlaceholder")}
                spellCheck={false}
                value={label}
                onChange={(event) => setLabel(event.target.value)}
              />
            </label>
            <label>
              {t("sessions.limit")}
              <select
                className="control"
                value={maxBytes}
                onChange={(event) => setLimit(Number(event.target.value))}
              >
                {SIZE_LIMITS.map((limit) => (
                  <option key={limit} value={limit}>
                    {fileSize(limit)}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <p className="tiny">{t("sessions.settingsNote")}</p>
        </div>
      </section>
      <section className="tablepanel" aria-label={t("sessions.list")}>
        <div className="panelhead">
          <strong>{t("sessions.list")}</strong>
          <div className="spacer" />
          <button type="button" className="toolbtn" onClick={() => void refresh()}>
            {t("sessions.refresh")}
          </button>
        </div>
        <div className="table-scroll recordings">
          <table className="packets">
            <thead>
              <tr>
                {columns.map((column) => (
                  <th key={column} className={`recording-${column}`}>
                    {t(`sessions.${column}`)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {list?.files.map((entry) => (
                <Row key={entry.file} entry={entry} />
              ))}
            </tbody>
          </table>
          {!list?.files.length && (
            <div className="empty">{t(list ? "sessions.none" : "sessions.reading")}</div>
          )}
        </div>
      </section>
    </>
  );
}

/** What a file holds, as the list shows it. */
export const kindText = ({ kind, diagnosis }: Pick<FolderEntry, "kind" | "diagnosis">) =>
  t(diagnosis ? "fileKind.DIAGNOSIS" : `fileKind.${kind}`);

function Row({ entry }: { entry: FolderEntry }) {
  const { file, bytes, modifiedUnixMillis, active } = entry;
  const selected = useRecordings((state) => state.selected === file);
  const select = useRecordings((state) => state.select);
  const recording = useCapture((state) => state.live.latest?.recording);
  // The folder was read before the last packets were written.
  const size = active && recording?.file === file ? recording.bytes : bytes;
  return (
    <tr className={selected ? "selected" : ""} data-file={file} onClick={() => select(file)}>
      <td title={file}>
        {/* For the keyboard. Its click also reaches the row. */}
        <button type="button" className="rowbtn" aria-pressed={selected}>
          <b>{file}</b>
        </button>
      </td>
      <td>{kindText(entry)}</td>
      <td>{fileSize(size)}</td>
      <td>{when(modifiedUnixMillis)}</td>
      <td className={active ? "bad" : ""}>{t(active ? "sessions.active" : "sessions.complete")}</td>
    </tr>
  );
}
