import { useEffect, useState } from "react";
import { AdapterInspector } from "./components/AdapterInspector";
import { DiagnosticsView } from "./components/DiagnosticsView";
import { GeneratorView } from "./components/GeneratorView";
import { Inspector } from "./components/Inspector";
import { ModeSwitch } from "./components/ModeSwitch";
import { NetworkView } from "./components/NetworkView";
import { Overview } from "./components/Overview";
import { Notices } from "./components/Notices";
import { PacketTable } from "./components/PacketTable";
import { RateChart } from "./components/RateChart";
import { RecordingInspector } from "./components/RecordingInspector";
import { SendingBanner } from "./components/SendingBanner";
import { SessionsView } from "./components/SessionsView";
import { Settings } from "./components/Settings";
import { Sidebar } from "./components/Sidebar";
import type { ViewName } from "./components/Sidebar";
import { Splitter } from "./components/Splitter";
import { Stats } from "./components/Stats";
import { StageInspector } from "./components/StageInspector";
import { StatusBar } from "./components/StatusBar";
import { Toolbar } from "./components/Toolbar";
import { UpdatePanel, UpdateToast } from "./components/Updates";
import { useCapture, useView } from "./lib/capture";
import { t, useLocale } from "./lib/i18n";
import { usePanelWidths } from "./lib/layout";
import { duration } from "./lib/packets";
import { startEventLog } from "./lib/events";
import { useRecordings } from "./lib/recordings";
import { startUpdateChecks } from "./lib/update";

/** How soon a plugged or unplugged adapter shows. */
const NIC_POLL_MS = 2000;

export function App() {
  const [widths, resize] = usePanelWidths();
  const [view, setView] = useState<ViewName>("overview");
  const locale = useLocale((state) => state.locale);
  // The overview and the settings fill the width; they have nothing to inspect.
  const inspector = view !== "overview" && view !== "settings";
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  useEffect(() => startEventLog(), []);
  useEffect(() => startUpdateChecks(), []);

  useEffect(() => {
    let timer: number | undefined;
    let ended = false;
    const poll = async () => {
      await useCapture.getState().refreshNics();
      if (!ended) timer = window.setTimeout(poll, NIC_POLL_MS);
    };
    void poll();
    return () => {
      ended = true;
      window.clearTimeout(timer);
    };
  }, []);

  return (
    <div className="app">
      <header className="titlebar">
        <svg
          className="brandmark"
          viewBox="0 0 32 32"
          fill="none"
          aria-hidden="true"
        >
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
        <div className="spacer" />
        <SendingBanner />
        <ModeSwitch />
      </header>
      <Toolbar
        onExport={(file) => {
          useRecordings.getState().select(file);
          setView("sessions");
        }}
      />
      <div
        className="workspace"
        style={{
          gridTemplateColumns: inspector
            ? `${widths.sidebar}px minmax(0, 1fr) ${widths.inspector}px`
            : `${widths.sidebar}px minmax(0, 1fr)`,
        }}
      >
        <Sidebar current={view} onOpen={setView} />
        <main className="main">
          <Splitter panel="sidebar" width={widths.sidebar} onResize={resize} />
          {view === "overview" && <Overview onOpen={setView} />}
          {view === "settings" && <Settings />}
          {view === "network" && <NetworkView />}
          {view === "diagnostics" && <DiagnosticsView />}
          {view === "generator" && <GeneratorView />}
          {view === "sessions" && <SessionsView />}
          {view === "capture" && (
            <>
              <PageHeading />
              <Notices />
              <Stats />
              <RateChart />
              <PacketTable />
            </>
          )}
          {inspector && (
            <Splitter
              panel="inspector"
              width={widths.inspector}
              onResize={resize}
            />
          )}
        </main>
        {view === "network" && <AdapterInspector />}
        {view === "diagnostics" && <StageInspector />}
        {view === "sessions" && (
          <RecordingInspector onOpenDiagnosis={() => setView("diagnostics")} />
        )}
        {(view === "capture" || view === "generator") && <Inspector />}
      </div>
      <StatusBar />
      <UpdateToast />
      <UpdatePanel />
    </div>
  );
}

function PageHeading() {
  const { latest } = useView();
  return (
    <div className="pageheading">
      <div>
        <div className="eyebrow">{t("page.eyebrow")}</div>
        <h1>{t("page.title")}</h1>
        <div className="description">{t("page.description")}</div>
      </div>
      <div className="heading-meta">
        {t("page.elapsed")}
        <strong>{latest ? duration(latest.elapsedMs) : "—"}</strong>
      </div>
    </div>
  );
}
