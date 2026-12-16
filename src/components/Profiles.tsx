import { useEffect, useState } from "react";
import type { HTMLAttributes } from "react";
import { adapterLabel } from "../lib/adapters";
import { useCapture } from "../lib/capture";
import { profileErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import { useProfileFiles } from "../lib/profileFiles";
import { isDirty, useProfiles } from "../lib/profiles";
import type { Loaded, ProfileDraft } from "../lib/profiles";
import { Icon } from "./Icon";
import { ProfileFileButtons, ProfileFileNotice, ProfileFilePanel } from "./ProfileFiles";

type TextField = "name" | "ipv4" | "target" | "ports" | "expectedRate" | "cameraId";

const relayFields = ["listen", "sender", "source", "destination", "destinationPort"] as const;

/** Edits saved profiles. Nothing here has a way to change macOS settings. */
export function Profiles() {
  const store = useProfiles();
  const { profiles, damagedFile, editing, busy, error, refresh, open } = store;
  const dirty = isDirty(store);
  const { panel, busy: fileBusy, close } = useProfileFiles();
  useEffect(() => {
    if (useProfiles.getState().profiles === null) void refresh();
  }, [refresh]);

  return (
    <div className="profiles" role="tabpanel" aria-label={t("profiles.title")}>
      <div className="profile-list">
        <button
          type="button"
          className="toolbtn"
          disabled={dirty || busy || fileBusy || !profiles}
          onClick={() => {
            close();
            open(null);
          }}
        >
          <Icon name="plus" /> {t("profiles.new")}
        </button>
        <ProfileFileButtons disabled={dirty || busy || !profiles} />
        {profiles?.map(({ id, profile }) => (
          <button
            key={id}
            type="button"
            className={`device ${id === editing ? "selected" : ""}`}
            aria-pressed={id === editing}
            disabled={busy || fileBusy || (dirty && id !== editing)}
            onClick={() => {
              close();
              if (id !== editing) open(id);
            }}
          >
            <span>
              <strong>{profile.name}</strong>
              <small className="mono">{profile.ipv4 ?? "—"}</small>
            </span>
          </button>
        ))}
        {profiles?.length === 0 && <div className="tiny">{t("profiles.none")}</div>}
        {dirty && profiles !== null && <div className="tiny">{t("profiles.dirty")}</div>}
      </div>
      <div className="profile-editor">
        {damagedFile && (
          <div className="notice warn">{t("profiles.damaged", { path: damagedFile })}</div>
        )}
        <ProfileFileNotice />
        {profiles && panel ? (
          <ProfileFilePanel panel={panel} />
        ) : profiles ? (
          <Editor key={editing} />
        ) : (
          error && (
            <div className="notice bad" role="alert">
              <span>{profileErrorText(error)}</span>
              <button type="button" className="toolbtn" onClick={() => void refresh()}>
                {t("profiles.retry")}
              </button>
            </div>
          )
        )}
      </div>
    </div>
  );
}

function LoadedNotice({ loaded: { profile, adapterMissing } }: { loaded: Loaded }) {
  const [port] = profile.ports;
  return (
    <div className={`notice ${adapterMissing ? "warn" : ""}`} data-testid="loaded">
      <span>
        {t("profiles.loaded", { name: profile.name })}{" "}
        {adapterMissing && t("profiles.adapterMissing", { name: profile.nic?.label ?? "" })}{" "}
        {port !== undefined &&
          profile.ports.length > 1 &&
          t("profiles.firstPort", { port, count: profile.ports.length })}{" "}
        {profile.relay && t("profiles.relayLoaded")}
      </span>
    </div>
  );
}

function Editor() {
  const store = useProfiles();
  const { editing, draft, busy, error, loaded, edit, revert, save, remove, load } = store;
  const nics = useCapture((state) => state.nics);
  const capturing = useCapture(({ run }) => run !== null && run.phase !== "ENDED");
  const [confirming, setConfirming] = useState(false);
  const dirty = isDirty(store);

  const adapters = (nics?.adapters ?? []).filter(({ fingerprint }) => fingerprint);
  const text = (
    key: TextField,
    label: MessageKey,
    placeholder: MessageKey,
    inputMode?: HTMLAttributes<HTMLInputElement>["inputMode"],
  ) => (
    <label>
      {t(label)}
      <input
        className={`control ${key === "name" ? "" : "mono"}`}
        placeholder={t(placeholder)}
        spellCheck={false}
        inputMode={inputMode}
        value={draft[key]}
        onChange={(event) => edit({ [key]: event.target.value } as Partial<ProfileDraft>)}
      />
    </label>
  );
  const editAlias = (index: number, change: Partial<ProfileDraft["aliases"][number]>) =>
    edit({ aliases: draft.aliases.map((row, at) => (at === index ? { ...row, ...change } : row)) });

  return (
    <form
      aria-label={t("profiles.editor")}
      onSubmit={(event) => {
        event.preventDefault();
        if (dirty) void save();
      }}
    >
      <fieldset className="settings" disabled={busy}>
        <div className="fields">
          {text("name", "profiles.name", "profiles.namePlaceholder")}
          <label>
            {t("profiles.adapter")}
            <select
              className="control"
              value={draft.nic?.fingerprint ?? ""}
              onChange={({ target: { value } }) => {
                const adapter = adapters.find(({ fingerprint }) => fingerprint === value);
                // Names in a profile have at most 64 characters.
                const label = adapter && adapterLabel(adapter).slice(0, 64).trim();
                edit({ nic: label ? { fingerprint: value, label } : null });
              }}
            >
              <option value="">{t("profiles.notSet")}</option>
              {draft.nic && !adapters.some((a) => a.fingerprint === draft.nic?.fingerprint) && (
                <option value={draft.nic.fingerprint}>
                  {t("toolbar.notPresent", { name: draft.nic.label })}
                </option>
              )}
              {adapters.map((adapter) => (
                <option key={adapter.fingerprint} value={adapter.fingerprint!}>
                  {adapterLabel(adapter)}
                </option>
              ))}
            </select>
          </label>
          {text("ipv4", "profiles.ipv4", "profiles.ipv4Placeholder")}
          {text("target", "profiles.target", "discovery.targetPlaceholder")}
          {text("ports", "profiles.ports", "profiles.portsPlaceholder")}
          {text("expectedRate", "profiles.rate", "profiles.ratePlaceholder", "decimal")}
          {text("cameraId", "profiles.camera", "profiles.cameraPlaceholder", "numeric")}
        </div>
        <div className="aliases">
          <div className="tiny">{t("profiles.aliases")}</div>
          {draft.aliases.map((alias, index) => (
            <div className="alias" key={index}>
              <input
                className="control mono"
                aria-label={t("profiles.aliasAddress", { number: index + 1 })}
                placeholder={t("discovery.targetPlaceholder")}
                spellCheck={false}
                value={alias.address}
                onChange={(event) => editAlias(index, { address: event.target.value })}
              />
              <input
                className="control"
                aria-label={t("profiles.aliasName", { number: index + 1 })}
                placeholder={t("profiles.namePlaceholder")}
                spellCheck={false}
                value={alias.name}
                onChange={(event) => editAlias(index, { name: event.target.value })}
              />
              <button
                type="button"
                className="iconbtn"
                aria-label={t("profiles.removeAlias", { number: index + 1 })}
                onClick={() => edit({ aliases: draft.aliases.filter((_, at) => at !== index) })}
              >
                <Icon name="clear" />
              </button>
            </div>
          ))}
          <button
            type="button"
            className="toolbtn"
            onClick={() => edit({ aliases: [...draft.aliases, { address: "", name: "" }] })}
          >
            <Icon name="plus" /> {t("profiles.addAlias")}
          </button>
        </div>
        <div className="aliases">
          <div className="tiny">{t("profiles.relay")}</div>
          <div className="fields relay-profile">
            {relayFields.map((field) => (
              <label key={field}>
                {t(`profiles.relay.${field}`)}
                <input
                  className="control mono"
                  placeholder={t(
                    field === "destinationPort"
                      ? "toolbar.portPlaceholder"
                      : "relay.addressPlaceholder",
                  )}
                  spellCheck={false}
                  inputMode={field === "destinationPort" ? "numeric" : undefined}
                  value={draft.relay[field]}
                  onChange={({ target: { value } }) =>
                    edit({ relay: { ...draft.relay, [field]: value } })
                  }
                />
              </label>
            ))}
          </div>
        </div>
        <p className="tiny">{t("profiles.note")}</p>
      </fieldset>
      <div className="editor-foot">
        {error && (
          <div className="notice bad" role="alert">
            {profileErrorText(error)}
          </div>
        )}
        {loaded && <LoadedNotice loaded={loaded} />}
        <fieldset className="settings" disabled={busy}>
          <div className="actions">
            <button type="submit" className="toolbtn primary" disabled={!dirty}>
              {t("profiles.save")}
            </button>
            <button type="button" className="toolbtn" disabled={!dirty} onClick={revert}>
              {t("profiles.revert")}
            </button>
            <button
              type="button"
              className="toolbtn"
              disabled={editing === null || dirty || capturing}
              title={t(capturing ? "profiles.loadBlocked" : "profiles.loadNote")}
              onClick={load}
            >
              {t("profiles.load")}
            </button>
            <div className="spacer" />
            {confirming ? (
              <>
                <button type="button" className="toolbtn danger" onClick={() => void remove()}>
                  {t("profiles.confirmDelete")}
                </button>
                <button type="button" className="toolbtn" onClick={() => setConfirming(false)}>
                  {t("profiles.keep")}
                </button>
              </>
            ) : (
              <button
                type="button"
                className="toolbtn"
                disabled={editing === null}
                onClick={() => setConfirming(true)}
              >
                {t("profiles.delete")}
              </button>
            )}
          </div>
        </fieldset>
      </div>
    </form>
  );
}
