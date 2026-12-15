// Runs before the page in a debug build that was started for the loopback check. It uses
// the same controls as a person, so the check covers them too.
const find = (selector) => document.querySelector(selector);
const text = (element) => element?.textContent.trim() ?? null;

/** React notices a new value only when the native setter is used. */
function enter(control, value) {
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(control), "value").set.call(control, value);
  control.dispatchEvent(
    new Event(control instanceof HTMLSelectElement ? "change" : "input", { bubbles: true }),
  );
}

function press(button) {
  if (!button || button.disabled) return false;
  button.click();
  return true;
}

window.traceCheck = {
  // Filled by src/lib/uiLog.ts.
  log: [],

  /** False until the page has loaded and the adapter list contains 127.0.0.1. */
  start(port) {
    // Demo has only simulated adapters and listens nowhere.
    if (find("[data-testid=demo-badge]")) {
      enter(find(".toolbar input.port"), String(port));
      return press(find(".toolbar button[type=submit]"));
    }
    const address = find(".toolbar select.address");
    if (![...(address?.options ?? [])].some(({ value }) => value === "127.0.0.1")) return false;
    enter(address, "127.0.0.1");
    enter(find(".toolbar input.port"), String(port));
    return press(find(".toolbar button[type=submit]"));
  },

  stop: () => press(find(".toolbar button.running")),

  select() {
    const row = find(".packets tr[data-seq]");
    row?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0 }));
    return row !== null;
  },

  record: () => press(find(".toolbar button.rec")),

  /** Answers before the page is loaded again, which would drop the answer. */
  mode(index) {
    const button = document.querySelectorAll(".modes .segment button")[index];
    if (!button || button.disabled) return false;
    setTimeout(() => button.click(), 100);
    return true;
  },

  korean() {
    enter(find("select.language"), "ko");
    return document.documentElement.lang;
  },

  widen() {
    const splitter = find(".splitter[data-panel=sidebar]");
    splitter.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    return true;
  },

  profiles() {
    press(document.querySelectorAll(".nav button")[1]);
    setTimeout(() => press([...document.querySelectorAll(".main [role=tab]")].at(-1)), 200);
    return true;
  },

  live: () => press(find(".inspector [role=tab]")),

  screen: () => ({
    live: find("[data-testid=live-pose]") && {
      state: find("[data-testid=live-state]").dataset.state,
      axes: Object.fromEntries(
        [...document.querySelectorAll("[data-testid=live-pose] .pose")].map((value) => [
          text(value.querySelector("span")),
          text(value.querySelector("strong")),
        ]),
      ),
      received: [...document.querySelectorAll("[data-testid=reception] dd")].map(text),
    },
    status: text(find(".toolbar .live")),
    page: {
      lang: document.documentElement.lang,
      sidebar: find(".splitter[data-panel=sidebar]")?.getAttribute("aria-valuenow") ?? null,
      demo: text(find("[data-testid=demo-badge]")),
      hash: window.location.hash,
    },
    stats: Object.fromEntries(
      [...document.querySelectorAll(".stat")].map((stat) => [
        stat.getAttribute("aria-label"),
        text(stat.querySelector(".statvalue")),
      ]),
    ),
    counters: text(find(".footer .group")),
    inspector: Object.fromEntries([
      ...[...document.querySelectorAll(".inspector dt")].map((name) => [
        text(name),
        text(name.nextElementSibling),
      ]),
      ...[...document.querySelectorAll(".inspector .pose")].map((value) => [
        text(value.querySelector("span")),
        text(value.querySelector("strong")),
      ]),
      ...[...document.querySelectorAll(".inspector .lens-row")].map((row) => [
        text(row.firstElementChild),
        text(row.lastElementChild),
      ]),
      ["payload", text(find(".inspector .hex"))?.replace(/\s/g, "") ?? null],
    ]),
  }),
};
