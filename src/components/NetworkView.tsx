import { useState } from "react";
import { useCapture } from "../lib/capture";
import { t } from "../lib/i18n";
import { clockTime } from "../lib/packets";
import { AdapterTable } from "./AdapterTable";
import { Discovery } from "./Discovery";
import { NicsNotice } from "./Notices";
import { Profiles } from "./Profiles";

const tabs = ["discovery", "profiles"] as const;

export function NetworkView() {
  const readAt = useCapture((state) => state.nicsReadAt);
  const [tab, setTab] = useState<(typeof tabs)[number]>("discovery");
  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("network.eyebrow")}</div>
          <h1>{t("network.title")}</h1>
          <div className="description">{t("network.description")}</div>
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
            {tabs.map((id) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={id === tab}
                className={id === tab ? "on" : ""}
                onClick={() => setTab(id)}
              >
                {t(`${id}.title`)}
              </button>
            ))}
          </div>
        </div>
        {tab === "discovery" ? <Discovery /> : <Profiles />}
      </section>
    </>
  );
}
