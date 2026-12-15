import { useEffect, useState } from "react";
import { appInfo } from "./lib/api";
import type { AppInfo } from "./lib/contracts";
import { t } from "./lib/i18n";

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    appInfo().then(setInfo, (error: unknown) => {
      console.error("app_info failed", error);
    });
  }, []);

  return (
    <div className="app">
      <header className="titlebar">
        <svg className="brandmark" viewBox="0 0 32 32" fill="none" aria-hidden="true">
          <path
            d="M3 16h6l4-10 6 20 4-10h6"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinejoin="round"
          />
          <path
            d="M4 9V4h5m14 0h5v5M4 23v5h5m14 0h5v-5"
            stroke="currentColor"
            strokeWidth="1.2"
            opacity=".7"
          />
        </svg>
        <div>
          <div className="brandname">
            OLKIV <span>TRACE</span>
          </div>
          <div className="subbrand">{t("app.subtitle")}</div>
        </div>
      </header>
      <main />
      <footer className="footer">
        <span>{t("status.localOnly")}</span>
        <span className="mono">
          {info ? `v${info.version} · ${info.os} ${info.arch}` : t("status.versionUnknown")}
        </span>
      </footer>
    </div>
  );
}
