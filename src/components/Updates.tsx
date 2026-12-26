import { useEffect, useRef } from "react";
import type { UpdateCommandError } from "../lib/api";
import { t } from "../lib/i18n";
import { noteLines, percent, useUpdates } from "../lib/update";
import type { UpdatePhase } from "../lib/update";

export function updateErrorText(error: UpdateCommandError): string {
  switch (error.code) {
    case "BUSY":
      return t("update.error.BUSY", {
        activity: t(`update.activity.${error.activity}`),
      });
    case "OFFLINE":
    case "SERVER":
    case "BAD_SIGNATURE":
    case "NOTHING_TO_INSTALL":
    case "ALREADY_RUNNING":
    case "INSTALL_FAILED":
    case "SETTINGS_UNAVAILABLE":
    case "NOT_IN_DEMO":
      return t(`update.error.${error.code}`);
    default:
      return t("update.error.OTHER");
  }
}

/**
 * The note at the first start, a new version, its download and the restart. It floats over
 * the bottom right corner, so it never moves the workspace.
 */
export function UpdateToast() {
  const {
    settings,
    state,
    error,
    postponed,
    panelOpen,
    save,
    install,
    restart,
    postpone,
  } = useUpdates();
  if (panelOpen || settings === null) return null;

  if (!settings.introSeen) {
    return (
      <section
        className="update-toast"
        role="status"
        aria-label={t("update.introTitle")}
      >
        <h2>{t("update.introTitle")}</h2>
        <p>{t("update.intro")}</p>
        <div className="actions">
          <button
            type="button"
            className="toolbtn primary"
            onClick={() => void save({ introSeen: true })}
          >
            {t("update.introOk")}
          </button>
          <button
            type="button"
            className="toolbtn"
            onClick={() => void save({ introSeen: true, autoCheck: false })}
          >
            {t("update.introOff")}
          </button>
        </div>
      </section>
    );
  }

  if (state.phase === "INSTALLED") {
    return (
      <section
        className="update-toast"
        role="status"
        aria-label={t("update.installedTitle")}
      >
        <h2>{t("update.installedTitle")}</h2>
        <p>{t("update.installed", { version: state.version })}</p>
        {error && <p className="bad">{updateErrorText(error)}</p>}
        <div className="actions">
          <button
            type="button"
            className="toolbtn primary"
            onClick={() => void restart()}
          >
            {t("update.restart")}
          </button>
        </div>
      </section>
    );
  }

  if (state.phase === "DOWNLOADING") {
    const done = percent(state.progress);
    return (
      <section
        className="update-toast"
        role="status"
        aria-label={t("update.downloadingTitle")}
      >
        <h2>{t("update.downloadingTitle")}</h2>
        <p>
          {done === null
            ? t("update.downloading", { version: state.update.version })
            : t("update.downloadingPercent", {
                version: state.update.version,
                percent: done,
              })}
        </p>
        <progress
          max={100}
          value={done ?? undefined}
          aria-label={t("update.downloadingTitle")}
        />
      </section>
    );
  }

  if (state.phase === "AVAILABLE" && postponed !== state.update.version) {
    const { update } = state;
    const lines = noteLines(update.notes);
    return (
      <section
        className="update-toast"
        role="status"
        aria-label={t("update.availableTitle")}
      >
        <h2>{t("update.available", { version: update.version })}</h2>
        <p className="muted">
          {t("update.availableNote", { current: update.current })}
        </p>
        {lines.length > 0 && (
          <ul className="notes">
            {lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        )}
        {error && <p className="bad">{updateErrorText(error)}</p>}
        <div className="actions">
          <button
            type="button"
            className="toolbtn primary"
            onClick={() => void install()}
          >
            {t("update.install")}
          </button>
          <button type="button" className="toolbtn" onClick={postpone}>
            {t("update.later")}
          </button>
        </div>
      </section>
    );
  }
  return null;
}

/** One line about the last check, for the panel and the settings screen. */
export function updateStatusText(state: UpdatePhase): string {
  switch (state.phase) {
    case "CHECKING":
      return t("update.checking");
    case "CURRENT":
      return t("update.current", { current: state.current });
    case "AVAILABLE":
      return t("update.available", { version: state.update.version });
    case "DOWNLOADING":
      return t("update.downloading", { version: state.update.version });
    case "INSTALLED":
      return t("update.installed", { version: state.version });
    default:
      return t("update.notChecked");
  }
}

/** Opened from the version in the status bar. */
export function UpdatePanel() {
  const { settings, state, error, panelOpen, save, check, setPanel } =
    useUpdates();
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!panelOpen) return;
    panel.current?.focus();
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") setPanel(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [panelOpen, setPanel]);
  if (!panelOpen || settings === null) return null;

  return (
    <section
      className="update-panel"
      ref={panel}
      tabIndex={-1}
      role="dialog"
      aria-label={t("update.panelTitle")}
    >
      <header>
        <h2>{t("update.panelTitle")}</h2>
        <button
          type="button"
          className="toolbtn"
          aria-label={t("update.close")}
          onClick={() => setPanel(false)}
        >
          ×
        </button>
      </header>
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
      <p className="muted">{t("update.autoNote")}</p>
      <p data-testid="update-status">{updateStatusText(state)}</p>
      {error && <p className="bad">{updateErrorText(error)}</p>}
      <div className="actions">
        <button
          type="button"
          className="toolbtn"
          disabled={state.phase === "CHECKING" || state.phase === "DOWNLOADING"}
          onClick={() => void check()}
        >
          {t("update.checkNow")}
        </button>
        {(state.phase === "AVAILABLE" || state.phase === "INSTALLED") && (
          <button
            type="button"
            className="toolbtn primary"
            onClick={() => {
              useUpdates.setState({ postponed: null });
              setPanel(false);
            }}
          >
            {t("update.show")}
          </button>
        )}
      </div>
    </section>
  );
}
