import { useRef } from "react";
import type { ImportCandidate } from "../lib/contracts";
import { profileFileErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { useProfileFiles } from "../lib/profileFiles";
import type { FilePanel } from "../lib/profileFiles";
import { useProfiles } from "../lib/profiles";
import { Icon } from "./Icon";

/** Both only open a panel. Nothing is saved or written before it is confirmed. */
export function ProfileFileButtons({ disabled }: { disabled: boolean }) {
  const { busy, preview, offerExport } = useProfileFiles();
  const none = useProfiles((state) => !state.profiles?.length);
  const picker = useRef<HTMLInputElement>(null);
  return (
    <div className="actions profile-files">
      <button
        type="button"
        className="toolbtn"
        disabled={disabled || busy}
        title={t("profileFiles.importNote")}
        onClick={() => picker.current?.click()}
      >
        {t("profileFiles.import")}
      </button>
      <button
        type="button"
        className="toolbtn"
        disabled={disabled || busy || none}
        title={t("profileFiles.exportNote")}
        onClick={offerExport}
      >
        {t("profileFiles.export")}
      </button>
      <input
        ref={picker}
        type="file"
        accept=".json,application/json"
        hidden
        data-testid="profile-file"
        onChange={({ target }) => {
          const file = target.files?.[0];
          if (file) void preview(file);
          // The same file can be picked again after it was corrected.
          target.value = "";
        }}
      />
    </div>
  );
}

/** The last result, or why there is none. */
export function ProfileFileNotice() {
  const { done, error, busy, reveal } = useProfileFiles();
  return (
    <>
      {error && (
        <div className="notice bad" role="alert">
          {t(`profileFiles.failed.${error.action}`, { reason: profileFileErrorText(error.reason) })}
        </div>
      )}
      {done?.kind === "IMPORTED" && (
        <div className="notice ok" role="status">
          {t("profileFiles.imported", { count: done.count })}
        </div>
      )}
      {done?.kind === "EXPORTED" && (
        <div className="notice ok" role="status">
          <span className="filename">
            {t("profileFiles.exported", { path: `${done.file.folder}/${done.file.file}` })}{" "}
            {t("profileFiles.privacy")}
          </span>
          <button type="button" className="toolbtn" disabled={busy} onClick={() => void reveal()}>
            {t("recordingInspector.reveal")}
          </button>
        </div>
      )}
    </>
  );
}

export function ProfileFilePanel({ panel }: { panel: FilePanel }) {
  return panel.kind === "EXPORT" ? <Export ids={panel.ids} /> : <Import panel={panel} />;
}

function Export({ ids }: { ids: number[] }) {
  const profiles = useProfiles((state) => state.profiles);
  const { busy, choose, writeExport, close } = useProfileFiles();
  return (
    <section className="profile-file" aria-label={t("profileFiles.exportTitle")}>
      <h3>{t("profileFiles.exportTitle")}</h3>
      <div className="notice warn">{t("profileFiles.privacy")}</div>
      <fieldset className="settings choices" disabled={busy}>
        {profiles?.map(({ id, profile }) => (
          <label key={id}>
            <input
              type="checkbox"
              checked={ids.includes(id)}
              onChange={({ target }) => choose(id, target.checked)}
            />
            <span>{profile.name}</span>
            <span className="mono tiny">{profile.ipv4 ?? "—"}</span>
          </label>
        ))}
      </fieldset>
      <div className="editor-foot actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={busy || ids.length === 0}
          onClick={() => void writeExport()}
        >
          <Icon name="download" /> {t("profileFiles.write", { count: ids.length })}
        </button>
        <button type="button" className="toolbtn" disabled={busy} onClick={close}>
          {t("profileFiles.cancel")}
        </button>
      </div>
    </section>
  );
}

const columns = ["name", "ipv4", "target", "ports", "remark"] as const;

function Import({
  panel: { file, candidates },
}: {
  panel: Extract<FilePanel, { kind: "IMPORT" }>;
}) {
  const { busy, confirmImport, close } = useProfileFiles();
  const sameName = candidates?.filter((one) => one.nameSaved || one.nameRepeated).length ?? 0;
  return (
    <section className="profile-file" aria-label={t("profileFiles.importTitle")}>
      <h3>{t("profileFiles.importTitle")}</h3>
      <p className="tiny mono filename">{file}</p>
      {candidates && (
        <p className="tiny" data-testid="import-summary">
          {t("profileFiles.found", { count: candidates.length })}{" "}
          {candidates.length > 0 && t("profileFiles.nothingSaved")}
        </p>
      )}
      {sameName > 0 && (
        <div className="notice warn">{t("profileFiles.sameName", { count: sameName })}</div>
      )}
      {candidates && candidates.length > 0 && (
        <table className="packets import-list">
          <thead>
            <tr>
              {columns.map((column) => (
                <th key={column}>{t(`profileFiles.${column}`)}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {candidates.map((candidate, index) => (
              <Candidate key={index} candidate={candidate} />
            ))}
          </tbody>
        </table>
      )}
      <div className="editor-foot actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={busy || !candidates?.length}
          onClick={() => void confirmImport()}
        >
          {t("profileFiles.add", { count: candidates?.length ?? 0 })}
        </button>
        <button type="button" className="toolbtn" disabled={busy} onClick={close}>
          {t("profileFiles.cancel")}
        </button>
      </div>
    </section>
  );
}

function Candidate({ candidate: { profile, nameSaved, nameRepeated } }: { candidate: ImportCandidate }) {
  return (
    <tr>
      <td>
        <b>{profile.name}</b>
      </td>
      <td>{profile.ipv4 ?? "—"}</td>
      <td>{profile.target ?? "—"}</td>
      <td>{profile.ports.join(", ") || "—"}</td>
      <td>
        {nameSaved && <div className="warn">{t("profileFiles.nameSaved")}</div>}
        {nameRepeated && <div className="warn">{t("profileFiles.nameRepeated")}</div>}
      </td>
    </tr>
  );
}
