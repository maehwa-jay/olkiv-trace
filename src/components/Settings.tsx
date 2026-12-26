import { useEffect, useState } from "react";
import { appInfo, revealFolder, settingsInfo } from "../lib/api";
import type { IpcError } from "../lib/api";
import type { AppInfo, SettingsInfo } from "../lib/contracts";
import { t, useLocale } from "../lib/i18n";
import type { Locale } from "../lib/i18n";
import { isDemo } from "../lib/mode";
import { useUpdates } from "../lib/update";
import { updateErrorText, updateStatusText } from "./Updates";

const SITE = "trace.olkivlabs.io";
const LICENSES = "github.com/maehwa-jay/olkiv-trace";

/** Collects what is set elsewhere and what the app knows about this Mac. Changes nothing of macOS. */
export function Settings() {
  const [info, setInfo] = useState<SettingsInfo | null>(null);
  const [error, setError] = useState<IpcError | null>(null);
  useEffect(() => {
    if (isDemo) return;
    settingsInfo().then(setInfo, (failure: IpcError) => setError(failure));
  }, []);

  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("settings.eyebrow")}</div>
          <h1>{t("settings.title")}</h1>
          <div className="description">{t("settings.description")}</div>
        </div>
      </div>
      {isDemo && <div className="notice">{t("settings.demo")}</div>}
      {error && (
        <div className="notice bad" role="alert">
          {t("settings.failed")}
        </div>
      )}
      <div className="settings-page">
        <General />
        <Updates />
        <Folders info={info} />
        <Capture info={info} />
        <About info={info} />
      </div>
    </>
  );
}

function Section({
  title,
  testId,
  children,
}: {
  title: string;
  testId: string;
  children: React.ReactNode;
}) {
  return (
    <section className="tablepanel settings-card" data-testid={testId}>
      <div className="panelhead">
        <strong>{title}</strong>
      </div>
      <div className="panelbody">{children}</div>
    </section>
  );
}

function General() {
  const { locale, setLocale } = useLocale();
  return (
    <Section title={t("settings.general")} testId="settings-general">
      <label className="settings-row">
        <span>{t("settings.language")}</span>
        <select
          className="control"
          value={locale}
          onChange={(event) => setLocale(event.target.value as Locale)}
        >
          <option value="en">English</option>
          <option value="ko">한국어</option>
        </select>
      </label>
      <p className="tiny">{t("settings.languageNote")}</p>
    </Section>
  );
}

function Updates() {
  const { settings, state, error, save, check } = useUpdates();
  return (
    <Section title={t("settings.updates")} testId="settings-updates">
      {settings === null ? (
        <p className="tiny">{t("settings.updatesUnavailable")}</p>
      ) : (
        <>
          <label className="switch">
            <input
              type="checkbox"
              checked={settings.autoCheck}
              onChange={(event) =>
                void save({ autoCheck: event.target.checked, introSeen: true })
              }
            />
            {t("update.auto")}
          </label>
          <p className="tiny">{t("update.autoNote")}</p>
          <p data-testid="settings-update-status">{updateStatusText(state)}</p>
          {error && <p className="bad">{updateErrorText(error)}</p>}
          <div className="actions">
            <button
              type="button"
              className="toolbtn"
              disabled={
                isDemo ||
                state.phase === "CHECKING" ||
                state.phase === "DOWNLOADING"
              }
              onClick={() => void check()}
            >
              {t("update.checkNow")}
            </button>
          </div>
        </>
      )}
    </Section>
  );
}

function Folders({ info }: { info: SettingsInfo | null }) {
  const [failed, setFailed] = useState(false);
  return (
    <Section title={t("settings.folders")} testId="settings-folders">
      <dl className="kv settings-kv">
        <dt>{t("settings.recordingsFolder")}</dt>
        <dd data-testid="recordings-folder">{info?.recordingsFolder ?? "—"}</dd>
      </dl>
      {info && !info.recordingsFolderExists && (
        <p className="tiny">{t("settings.folderNotYet")}</p>
      )}
      <div className="actions">
        <button
          type="button"
          className="toolbtn"
          disabled={!info}
          onClick={() =>
            revealFolder().then(
              () => setFailed(false),
              () => setFailed(true),
            )
          }
        >
          {t("settings.reveal")}
        </button>
      </div>
      {failed && <p className="bad">{t("settings.revealFailed")}</p>}
      <p className="tiny">{t("settings.folderNote")}</p>
    </Section>
  );
}

const accessTone = { GRANTED: "", DENIED: "bad", UNKNOWN: "unknown" } as const;

function Capture({ info }: { info: SettingsInfo | null }) {
  const access = info?.passiveCapture ?? null;
  return (
    <Section title={t("settings.capture")} testId="settings-capture">
      <div className="settings-row">
        <span>{t("settings.passiveCapture")}</span>
        {access ? (
          <span
            className={`cell-tag ${accessTone[access]}`}
            data-testid="capture-access"
          >
            {t(`settings.access.${access}`)}
          </span>
        ) : (
          <span>—</span>
        )}
      </div>
      {access && <p className="tiny">{t(`settings.accessNote.${access}`)}</p>}
      <p className="tiny">{t("settings.directUdp")}</p>
    </Section>
  );
}

function About({ info }: { info: SettingsInfo | null }) {
  const app = useAppInfo();
  const rows: [string, string][] = [
    [t("settings.version"), app?.version ?? "—"],
    [t("settings.macos"), info?.osVersion ?? "—"],
    [t("settings.chip"), app?.arch ?? "—"],
    [t("settings.dataFolder"), info?.dataFolder ?? "—"],
    [t("settings.privacy"), `${SITE}/privacy/`],
    [t("settings.support"), `${SITE}/support/`],
    [t("settings.licenses"), LICENSES],
  ];
  return (
    <Section title={t("settings.about")} testId="settings-about">
      <dl className="kv settings-kv">
        {rows.map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <p className="tiny">{t("settings.licensesNote")}</p>
    </Section>
  );
}

/** What the status bar shows, from the same command. */
function useAppInfo(): AppInfo | null {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    appInfo().then(setInfo, () => setInfo(null));
  }, []);
  return info;
}
