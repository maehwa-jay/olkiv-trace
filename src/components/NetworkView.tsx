import { useCapture } from "../lib/capture";
import { t } from "../lib/i18n";
import { networkTabs, useNetwork } from "../lib/network";
import { clockTime } from "../lib/packets";
import { AdapterTable } from "./AdapterTable";
import { ChangePanel } from "./ChangePanel";
import { Discovery } from "./Discovery";
import { NicsNotice } from "./Notices";
import { Profiles } from "./Profiles";
import { ReachPanel } from "./ReachPanel";
import { RelayPanel } from "./RelayPanel";
import { RoutesPanel } from "./RoutesPanel";
import { SecondaryPanel } from "./SecondaryPanel";
import { SnapshotsPanel } from "./SnapshotsPanel";

export function NetworkView() {
  const readAt = useCapture((state) => state.nicsReadAt);
  const { tab, openTab } = useNetwork();
  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("network.eyebrow")}</div>
          <h1>{t("network.title")}</h1>
          <div className="description" data-testid="tab-explanation">
            {t(`${tab}.explain`)}
          </div>
        </div>
        <div className="heading-meta">
          {t("network.readAt")}
          <strong>{readAt === null ? "—" : clockTime(readAt * 1000).slice(0, 8)}</strong>
        </div>
      </div>
      <NicsNotice />
      <AdapterTable />
      <section className="tablepanel">
        <div className="panelhead">
          <div className="tabs" role="tablist">
            {networkTabs.map((id) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={id === tab}
                className={id === tab ? "on" : ""}
                onClick={() => openTab(id)}
              >
                {t(`${id}.title`)}
              </button>
            ))}
          </div>
        </div>
        {tab === "discovery" && <Discovery />}
        {tab === "reach" && <ReachPanel />}
        {tab === "routes" && <RoutesPanel />}
        {tab === "snapshots" && <SnapshotsPanel />}
        {tab === "change" && <ChangePanel />}
        {tab === "secondary" && <SecondaryPanel />}
        {tab === "relay" && <RelayPanel />}
        {tab === "profiles" && <Profiles />}
      </section>
    </>
  );
}
