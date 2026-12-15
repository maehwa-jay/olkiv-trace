/**
 * Live or Demo. The mode belongs to one load of the page: a switch loads the page again, so
 * no store, timer or answer of one mode can reach the other. A start of the app has no
 * hash, so it is always Live.
 */
const DEMO_HASH = "#demo";

export const isDemo = window.location.hash === DEMO_HASH;

export function switchMode(): void {
  const { pathname } = window.location;
  window.history.replaceState(null, "", isDemo ? pathname : pathname + DEMO_HASH);
  window.location.reload();
}
