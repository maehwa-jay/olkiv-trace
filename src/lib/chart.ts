import type { RateSample } from "./capture";

/** A longer pause between samples means the UI got no data, so the line is broken. */
const MAX_SAMPLE_GAP_MS = 1500;
const INTERVALS = 5;

export interface Scale {
  step: number;
  max: number;
}

/** Five round steps that leave some room above the highest value. */
export function rateScale(highest: number): Scale {
  const wanted = Math.max(highest * 1.05, 1) / INTERVALS;
  const magnitude = 10 ** Math.floor(Math.log10(wanted));
  const factor = [1, 1.5, 2, 3, 5, 10].find((factor) => factor * magnitude >= wanted)!;
  const step = factor * magnitude;
  return { step, max: step * INTERVALS };
}

/** The measured values of one stream from `fromMs` on, split where values are missing. */
export function rateLines(
  samples: readonly RateSample[],
  stream: string,
  fromMs: number,
): { atMs: number; pps: number }[][] {
  const lines: { atMs: number; pps: number }[][] = [];
  let previous: number | null = null;
  for (const { atMs, pps } of samples) {
    if (atMs < fromMs) continue;
    const value = pps[stream];
    if (value == null) {
      previous = null;
      continue;
    }
    if (previous === null || atMs - previous > MAX_SAMPLE_GAP_MS) lines.push([]);
    lines.at(-1)!.push({ atMs, pps: value });
    previous = atMs;
  }
  return lines;
}
