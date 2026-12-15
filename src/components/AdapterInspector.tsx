import { adapterTitle, maskOf, speedText } from "../lib/adapters";
import { useCapture } from "../lib/capture";
import type { Adapter, Ipv4Assignment, NetworkService } from "../lib/contracts";
import { t } from "../lib/i18n";
import { findById, useNetwork } from "../lib/network";
import { linkState, linkTone } from "./AdapterTable";
import { Icon } from "./Icon";

/** Keeps the state in use and the saved settings apart, because they can differ. */
export function AdapterInspector() {
  const nics = useCapture((state) => state.nics);
  const selected = useNetwork((state) => state.selected);
  const adapter = findById(nics?.adapters, selected);
  return (
    <aside className="inspector" aria-label={t("adapter.title")}>
      {adapter ? (
        <Details adapter={adapter} />
      ) : (
        <>
          <div className="inspect-head">
            <h2>{t("adapter.title")}</h2>
          </div>
          <div className="inspect-section tiny">
            {t(selected ? "adapter.gone" : "adapter.empty")}
          </div>
        </>
      )}
    </aside>
  );
}

type Line = [label: string, value: string | null];

function Lines({ lines }: { lines: Line[] }) {
  return (
    <dl className="kv">
      {lines.map(([label, value], index) => (
        <div key={index}>
          <dt>{label}</dt>
          <dd>{value ?? t("unknown")}</dd>
        </div>
      ))}
    </dl>
  );
}

const addressLines = (assignments: Ipv4Assignment[]): Line[] =>
  assignments.flatMap(({ address, prefix }): Line[] => [
    [t("adapter.ipv4"), prefix === null ? address : `${address}/${prefix}`],
    [t("adapter.mask"), prefix === null ? null : maskOf(prefix)],
  ]);

function Details({ adapter }: { adapter: Adapter }) {
  const { bsdName, kind, mac, hardwareMac, hardwareName, ipv4, gateway, services } = adapter;
  const link = linkState(adapter);
  const openTab = useNetwork((state) => state.openTab);
  const changeable = kind === "ETHERNET" && adapter.present;
  return (
    <>
      <div className="inspect-head">
        <div className="row">
          <h2>{adapterTitle(adapter) ?? bsdName ?? t("unknown")}</h2>
          <span className={`pill ${linkTone[link]}`}>
            <i className="dot" /> {t(`link.${link}`)}
          </span>
        </div>
        <div className="tiny mono">
          {bsdName ?? "—"} · {t(`adapterKind.${kind}`)}
        </div>
      </div>
      <div className="inspect-section">
        <h3>{t("adapter.identity")}</h3>
        <Lines
          lines={[
            [t("adapter.hardware"), hardwareName],
            [t("adapter.mac"), mac],
            [t("adapter.hardwareMac"), hardwareMac],
          ]}
        />
        {!adapter.fingerprint && <p className="tiny">{t("adapter.noFingerprint")}</p>}
      </div>
      <div className="inspect-section" data-testid="current">
        <h3>{t("adapter.current")}</h3>
        {adapter.present ? (
          <Lines
            lines={[
              [t("adapter.speed"), adapter.speedBps === null ? null : speedText(adapter.speedBps)],
              ...(ipv4.length > 0
                ? addressLines(ipv4)
                : ([[t("adapter.ipv4"), t("adapter.none")]] satisfies Line[])),
              [t("adapter.gateway"), gateway],
              [t("adapter.defaultRoute"), t(adapter.defaultRoute ? "yes" : "no")],
            ]}
          />
        ) : (
          <p className="tiny">{t("adapter.absent")}</p>
        )}
      </div>
      <div className="inspect-section" data-testid="saved">
        <h3>{t("adapter.saved")}</h3>
        {services.length === 0 && <p className="tiny">{t("adapter.noService")}</p>}
        {services.map((service) => (
          <Service key={service.id} service={service} />
        ))}
      </div>
      <div className="inspect-section">
        <h3>{t("adapter.change")}</h3>
        <p className="tiny">{t(`lock.${kind}`)}</p>
        <button
          type="button"
          className="toolbtn"
          disabled={!changeable}
          onClick={() => openTab("change")}
        >
          {!changeable && <Icon name="lock" />} {t("adapter.changeButton")}
        </button>
      </div>
    </>
  );
}

function Service({ service }: { service: NetworkService }) {
  const { name, enabled, ipv4Method, staticIpv4, staticRouter } = service;
  return (
    <Lines
      lines={[
        [t("adapter.service"), name],
        [t("adapter.enabled"), t(enabled ? "yes" : "no")],
        [t("adapter.method"), t(`method.${ipv4Method}`)],
        ...addressLines(staticIpv4),
        ...(ipv4Method === "STATIC"
          ? ([[t("adapter.router"), staticRouter ?? t("adapter.none")]] satisfies Line[])
          : []),
      ]}
    />
  );
}
