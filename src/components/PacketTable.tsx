import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { useCapture, useView } from "../lib/capture";
import type { ObservedPacket } from "../lib/contracts";
import { isTestSignal, useGenerator } from "../lib/generator";
import { t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import {
  clockTime,
  count,
  kindLabel,
  packetFilter,
  packetKind,
  payloadLength,
} from "../lib/packets";
import type { PacketTab } from "../lib/packets";
import { useSize } from "../lib/size";
import { Icon } from "./Icon";

/** Must equal the height of `.packets tr` in app.css. */
const ROW = 30;
const OVERSCAN = 6;

const tabs: { tab: PacketTab; label: MessageKey }[] = [
  { tab: "ALL", label: "table.all" },
  { tab: "FREED", label: "table.freed" },
  { tab: "OTHER", label: "table.other" },
];
const columns = [
  "number",
  "time",
  "source",
  "destination",
  "port",
  "type",
  "bytes",
  "camera",
] as const;
const tagClass = { D1: "", INVALID_D1: "bad", OTHER: "other" };

export function PacketTable() {
  const { latest, history } = useView();
  const started = useCapture((state) => state.run !== null);
  const [tab, setTab] = useState<PacketTab>("ALL");
  const [text, setText] = useState("");

  // Newest first.
  const rows = useMemo(
    () => history.packets.filter(packetFilter(tab, text)).reverse(),
    [history.packets, tab, text],
  );
  const total = history.packets.length;
  const capturePoint = (rows[0] ?? history.packets.at(-1))?.flow.capturePoint;

  return (
    <section className="tablepanel">
      <div className="panelhead">
        <div className="tabs" role="tablist">
          {tabs.map(({ tab: id, label }) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={id === tab}
              className={id === tab ? "on" : ""}
              onClick={() => setTab(id)}
            >
              {t(label)}
            </button>
          ))}
        </div>
        <div className="spacer" />
        <div className="filter">
          <Icon name="search" />
          <input
            aria-label={t("table.filter")}
            placeholder={t("table.filterPlaceholder")}
            spellCheck={false}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
        </div>
        <button
          type="button"
          className="iconbtn"
          aria-label={t("table.clearFilter")}
          title={t("table.clearFilter")}
          disabled={text === ""}
          onClick={() => setText("")}
        >
          <Icon name="clear" />
        </button>
      </div>
      {/* A new filter starts again at the newest packet. */}
      <Rows
        key={`${tab} ${text}`}
        rows={rows}
        empty={t(total > 0 ? "table.noMatch" : started ? "table.none" : "table.idle")}
      />
      <div className="tablefoot">
        <span>
          {latest &&
            t("table.showing", { shown: count(rows.length), total: count(total) })}
          {latest && latest.omittedPackets > 0 && (
            <span className="warn">
              {" · "}
              {t("table.omitted", { count: count(latest.omittedPackets) })}
            </span>
          )}
        </span>
        {capturePoint && <span>{t("table.capturePoint", { point: capturePoint })}</span>}
      </div>
    </section>
  );
}

function Rows({ rows, empty }: { rows: ObservedPacket[]; empty: string }) {
  const selected = useCapture((state) => state.selected);
  const select = useCapture((state) => state.select);
  const [scroller, { height }] = useSize<HTMLDivElement>();
  const [scrollTop, setScrollTop] = useState(0);
  /** The first visible packet, unless the list is at the top and follows new packets. */
  const anchor = useRef<{ seq: number; offset: number } | null>(null);

  // New rows are added above, so without this the rows would move under the reader.
  useLayoutEffect(() => {
    if (!anchor.current) return;
    const { seq, offset } = anchor.current;
    const index = rows.findIndex((packet) => packet.seq <= seq);
    const element = scroller.current!;
    element.scrollTop = (index < 0 ? rows.length : index) * ROW + offset;
    setScrollTop(element.scrollTop);
  }, [rows, scroller]);

  const onScroll = () => {
    const top = scroller.current!.scrollTop;
    const first = rows[Math.floor(top / ROW)];
    anchor.current = top < 1 || !first ? null : { seq: first.seq, offset: top % ROW };
    setScrollTop(top);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || rows.length === 0) return;
    event.preventDefault();
    const current = rows.findIndex((packet) => packet.seq === selected?.seq);
    const next = current < 0 ? 0 : Math.min(Math.max(current + step, 0), rows.length - 1);
    select(rows[next]!);
    const element = scroller.current!;
    // The sticky header covers one row.
    const lowest = (next + 2) * ROW - element.clientHeight;
    if (next * ROW < element.scrollTop) element.scrollTop = next * ROW;
    else if (lowest > element.scrollTop) element.scrollTop = lowest;
  };

  const first = Math.max(Math.floor(scrollTop / ROW) - OVERSCAN, 0);
  const last = Math.min(Math.ceil((scrollTop + height) / ROW) + OVERSCAN, rows.length);

  return (
    <div
      className="table-scroll"
      ref={scroller}
      tabIndex={0}
      aria-label={t("table.all")}
      onScroll={onScroll}
      onKeyDown={onKeyDown}
    >
      <table className="packets" aria-rowcount={rows.length + 1}>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column} className={column}>
                {t(`table.${column}`)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <Gap rows={first} />
          {rows.slice(first, last).map((packet, index) => (
            <Row
              key={packet.seq}
              packet={packet}
              rowIndex={first + index + 2}
              selected={packet.seq === selected?.seq}
              onSelect={select}
            />
          ))}
          <Gap rows={rows.length - last} />
        </tbody>
      </table>
      {rows.length === 0 && <div className="empty">{empty}</div>}
    </div>
  );
}

function Gap({ rows }: { rows: number }) {
  return rows > 0 ? (
    <tr className="gap" aria-hidden="true">
      <td colSpan={columns.length} height={rows * ROW} />
    </tr>
  ) : null;
}

interface RowProps {
  packet: ObservedPacket;
  rowIndex: number;
  selected: boolean;
  onSelect: (packet: ObservedPacket) => void;
}

function Row({ packet, rowIndex, selected, onSelect }: RowProps) {
  const kind = packetKind(packet);
  const { src, dst } = packet.flow;
  const test = useGenerator((state) => isTestSignal(state.runs, src, packet.unixMicros));
  return (
    <tr
      data-seq={packet.seq}
      className={selected ? "selected" : ""}
      aria-selected={selected}
      aria-rowindex={rowIndex}
      // A click would miss, because new packets can move the row before the release.
      onMouseDown={(event) => {
        if (event.button === 0) onSelect(packet);
      }}
    >
      <td>{packet.seq}</td>
      <td>{clockTime(packet.unixMicros)}</td>
      <td>{src}</td>
      <td className={dst.address ? "" : "neutral"}>{dst.address ?? t("unknown")}</td>
      <td>{dst.port}</td>
      <td>
        <span className={`cell-tag ${test ? "test" : tagClass[kind]}`}>
          {test ? t("testSignal.tag") : kindLabel(kind)}
        </span>
      </td>
      <td>{payloadLength(packet)}</td>
      <td>{packet.d1 ? String(packet.d1.cameraId).padStart(2, "0") : "—"}</td>
    </tr>
  );
}
