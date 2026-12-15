import type { KeyboardEvent, PointerEvent } from "react";
import { t } from "../lib/i18n";
import { limits } from "../lib/layout";
import type { Panel } from "../lib/layout";

const KEY_STEP = 16;

interface SplitterProps {
  panel: Panel;
  width: number;
  onResize: (panel: Panel, width: number) => void;
}

/** A handle on the inner edge of a side panel, for the mouse and the arrow keys. */
export function Splitter({ panel, width, onResize }: SplitterProps) {
  /** Moving right makes the left panel wider and the right panel narrower. */
  const direction = panel === "sidebar" ? 1 : -1;

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    onResize(panel, panel === "sidebar" ? event.clientX : window.innerWidth - event.clientX);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -KEY_STEP, ArrowRight: KEY_STEP }[event.key];
    if (!step) return;
    event.preventDefault();
    onResize(panel, width + step * direction);
  };

  return (
    <div
      className="splitter"
      data-panel={panel}
      role="separator"
      aria-orientation="vertical"
      aria-label={t(`splitter.${panel}`)}
      aria-valuenow={width}
      aria-valuemin={limits[panel].min}
      aria-valuemax={limits[panel].max}
      tabIndex={0}
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={onPointerMove}
      onKeyDown={onKeyDown}
    />
  );
}
