import { ANY_ADDRESS, findAdapter, useCapture, useCaptureStatus } from "../lib/capture";
import type { CaptureStatus } from "../lib/capture";
import type { Adapter, SourceRequest } from "../lib/contracts";
import { t } from "../lib/i18n";
import { Icon } from "./Icon";

export const statusTone: Record<CaptureStatus, "ok" | "warn" | "bad" | "neutral"> = {
  IDLE: "neutral",
  STARTING: "neutral",
  WAITING: "warn",
  CAPTURING: "ok",
  NO_VALID_D1: "warn",
  STALE: "warn",
  DISCONNECTED: "bad",
  PERMISSION_DENIED: "bad",
  FAILED: "bad",
  STOPPED: "neutral",
};

function adapterName(adapter: Adapter): string {
  const name = adapter.services.find((service) => service.name)?.name ?? adapter.hardwareName;
  return name ? `${adapter.bsdName} · ${name}` : `${adapter.bsdName}`;
}

export function Toolbar() {
  const { nics, draft, run, paused, edit, start, stop, togglePause } = useCapture();
  const status = useCaptureStatus();
  const idle = !run || run.phase === "ENDED";
  const direct = draft.provider === "DIRECT_UDP";

  // Interfaces that macOS creates for itself have neither a service nor an address.
  const adapters = (nics?.adapters ?? []).filter(
    ({ bsdName, present, services, ipv4 }) =>
      bsdName && present && (services.length > 0 || ipv4.length > 0),
  );
  const chosen = findAdapter(nics, draft.interface);
  const addresses = (draft.interface ? (chosen ? [chosen] : []) : adapters).flatMap((adapter) =>
    adapter.ipv4.map(({ address }) => address),
  );
  if (draft.address !== ANY_ADDRESS && !addresses.includes(draft.address)) {
    addresses.unshift(draft.address);
  }

  return (
    <form
      className="toolbar"
      onSubmit={(event) => {
        event.preventDefault();
        if (idle) void start();
      }}
    >
      {idle ? (
        <button key="start" type="submit" className="toolbtn primary">
          <Icon name="play" /> {t("toolbar.start")}
        </button>
      ) : (
        <button
          key="stop"
          type="button"
          className="toolbtn primary running"
          disabled={run.phase !== "RUNNING"}
          onClick={() => void stop()}
        >
          <Icon name="stop" /> {t("toolbar.stop")}
        </button>
      )}
      <button
        type="button"
        className={`toolbtn ${paused ? "paused" : ""}`}
        aria-pressed={paused !== null}
        disabled={!run}
        title={t(paused ? "toolbar.resume" : "toolbar.pause")}
        onClick={togglePause}
      >
        <Icon name={paused ? "play" : "pause"} />
        {t(paused ? "toolbar.resume" : "toolbar.pause")}
      </button>
      <button type="button" className="toolbtn rec" disabled title={t("nav.unavailable")}>
        <Icon name="rec" /> {t("toolbar.record")}
      </button>
      <div className="sep" />
      <fieldset className="settings" disabled={!idle}>
        <select
          className="control provider"
          aria-label={t("toolbar.provider")}
          value={draft.provider}
          onChange={(event) =>
            edit({ provider: event.target.value as SourceRequest["provider"] })
          }
        >
          <option value="DIRECT_UDP">{t("mode.DIRECT_UDP")}</option>
          <option value="PCAP">{t("mode.PCAP")}</option>
        </select>
        <select
          className="control interface"
          aria-label={t("toolbar.interface")}
          value={draft.interface}
          onChange={(event) => edit({ interface: event.target.value, address: ANY_ADDRESS })}
        >
          <option value="">
            {t(direct ? "toolbar.allInterfaces" : "toolbar.chooseInterface")}
          </option>
          {draft.interface && !adapters.some(({ bsdName }) => bsdName === draft.interface) && (
            <option value={draft.interface}>
              {t("toolbar.notPresent", { name: draft.interface })}
            </option>
          )}
          {adapters.map((adapter) => (
            <option key={adapter.bsdName} value={adapter.bsdName!}>
              {adapterName(adapter)}
            </option>
          ))}
        </select>
        {direct ? (
          <select
            className="control address"
            aria-label={t("toolbar.address")}
            value={draft.address}
            onChange={(event) => edit({ address: event.target.value })}
          >
            <option value={ANY_ADDRESS}>{t("toolbar.anyAddress")}</option>
            {addresses.map((address) => (
              <option key={address} value={address}>
                {address}
              </option>
            ))}
          </select>
        ) : (
          <label className="check" title={t("toolbar.promiscuousNote")}>
            <input
              type="checkbox"
              checked={draft.promiscuous}
              onChange={(event) => edit({ promiscuous: event.target.checked })}
            />
            {t("toolbar.promiscuous")}
          </label>
        )}
        <input
          className="control mono port"
          aria-label={t("toolbar.port")}
          title={t("toolbar.port")}
          placeholder={t(direct ? "toolbar.portPlaceholder" : "toolbar.portOptional")}
          inputMode="numeric"
          value={draft.port}
          onChange={(event) => edit({ port: event.target.value })}
        />
        <input
          className="control mono rate"
          aria-label={t("toolbar.rate")}
          title={t("toolbar.rate")}
          placeholder={t("toolbar.ratePlaceholder")}
          inputMode="decimal"
          value={draft.expectedRate}
          onChange={(event) => edit({ expectedRate: event.target.value })}
        />
      </fieldset>
      <div className="spacer" />
      <span className={`live ${statusTone[status]}`} role="status">
        <i className="dot" /> {t(`capture.${status}`)}
      </span>
      <div className="sep" />
      <button type="button" className="toolbtn" disabled title={t("nav.unavailable")}>
        <Icon name="download" /> {t("toolbar.export")}
      </button>
    </form>
  );
}
