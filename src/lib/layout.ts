import { useEffect, useState } from "react";

export const limits = {
  sidebar: { min: 180, normal: 206, max: 320 },
  inspector: { min: 300, normal: 318, max: 480 },
};
export type Panel = keyof typeof limits;
export type Widths = Record<Panel, number>;

/** The packet table and the metrics stay readable from this width on. */
const MIN_MAIN = 640;
const STORAGE_KEY = "trace.panels";

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), max);

/** Keeps each panel in its limits and leaves room for the middle. */
export function fitWidths(wanted: Widths, windowWidth: number): Widths {
  const { sidebar, inspector } = limits;
  const left = clamp(wanted.sidebar, sidebar.min, sidebar.max);
  const right = clamp(
    Math.min(wanted.inspector, windowWidth - MIN_MAIN - left),
    inspector.min,
    inspector.max,
  );
  return {
    inspector: right,
    sidebar: clamp(Math.min(left, windowWidth - MIN_MAIN - right), sidebar.min, sidebar.max),
  };
}

function storedWidths(): Widths {
  const widths = { sidebar: limits.sidebar.normal, inspector: limits.inspector.normal };
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    for (const panel of Object.keys(widths) as Panel[]) {
      const value = (stored as Partial<Widths> | null)?.[panel];
      if (typeof value === "number" && Number.isFinite(value)) widths[panel] = value;
    }
  } catch (error) {
    console.error("stored panel widths are not readable", error);
  }
  return widths;
}

/** Panel widths that fit the window, and a setter that also stores them. */
export function usePanelWidths(): [Widths, (panel: Panel, width: number) => void] {
  const [wanted, setWanted] = useState(storedWidths);
  const [windowWidth, setWindowWidth] = useState(window.innerWidth);
  useEffect(() => {
    const onResize = () => setWindowWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const widths = fitWidths(wanted, windowWidth);
  const resize = (panel: Panel, width: number) => {
    const next = fitWidths({ ...widths, [panel]: width }, windowWidth);
    setWanted(next);
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch (error) {
      console.error("panel widths were not stored", error);
    }
  };
  return [widths, resize];
}
