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
    // The app opens on the overview; a person goes to the capture screen first.
    press(find(".nav button[data-view=capture]"));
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
    press(find(".nav button[data-view=network]"));
    setTimeout(() => press([...document.querySelectorAll(".main [role=tab]")].at(-1)), 200);
    return true;
  },

  /** False until the page has loaded. Sweeps pan by 10 degrees in 4 seconds. */
  generate(port, rate, time = "10") {
    const open = find(".nav button[data-view=generator]");
    if (!press(open)) return false;
    setTimeout(() => {
      const form = find(".generator form");
      const fields = (group) => [...form.querySelectorAll(`.fields.${group} .control`)];
      const [source, destination, udpPort] = fields("path");
      enter(source, "127.0.0.1");
      enter(destination, "127.0.0.1");
      enter(udpPort, String(port));
      const values = ["7", "-45.5", "12.25", "-1", "1234.5", "-567.75", "1500.125", "1000", "65535"];
      fields("values").forEach((field, index) => enter(field, values[index]));
      enter(fields("pattern")[0], "AXIS");
      setTimeout(() => {
        const [, , , , pps, seconds] = fields("pattern");
        enter(pps, rate);
        enter(seconds, time);
        setTimeout(() => press(form.querySelector("button[type=submit]")), 100);
      }, 100);
    }, 200);
    return true;
  },

  /** False until the plan is shown. */
  approve() {
    const statement = find(".generator .route-approval input");
    if (!statement || statement.checked) return false;
    statement.click();
    setTimeout(() => press(find(".generator .actions .primary")), 100);
    return true;
  },

  /** False until the adapter list contains lo0. */
  ping() {
    if (!press(find(".nav button[data-view=network]"))) return false;
    setTimeout(() => {
      const all = find(".adapters .check input");
      if (all && !all.checked) all.click();
      press(document.querySelectorAll(".main [role=tab]")[1]);
      setTimeout(() => {
        press(find("tr[data-adapter=lo0] .rowbtn"));
        setTimeout(() => {
          enter(find(".reach form input"), "127.0.0.1");
          setTimeout(() => press(find(".reach form button")), 100);
        }, 100);
      }, 100);
    }, 200);
    return true;
  },

  /** False until the approval is asked for. */
  approvePing: () => press(find(".reach .approval .primary")),

  captureView: () => press(find(".nav button[data-view=capture]")),

  endSignal: () => press(find("[data-testid=sending] button")),

  signal: () => ({
    destination: find(".generator .fields.path input")?.value ?? null,
    plan: find(".generator .route-approval") !== null,
    path: [...document.querySelectorAll("[data-testid=signal-path] dd")].map(text),
    banner: text(find("[data-testid=sending]")),
    counters: [...document.querySelectorAll("[data-testid=signal-counters] dd")].map(text),
    ended: text(find("[data-testid=signal-ended]")),
    alert: text(find(".main [role=alert]")),
    tags: [...new Set([...document.querySelectorAll(".packets .cell-tag")].map(text))],
  }),

  reload() {
    setTimeout(() => window.location.reload(), 100);
    return true;
  },

  /** Opens the update panel from the version in the status bar, and presses Check now. */
  updateCheck() {
    if (!find(".update-panel")) press(find(".footer-version"));
    return press(find(".update-panel .actions .toolbtn:not(.primary)"));
  },

  /** Presses OK in the note of the first start. */
  updateIntro: () => press(find(".update-toast:not(:has(progress)) .actions .primary")),

  /** Presses Install of the notice; the panel is closed first. */
  updateInstall() {
    if (find(".update-panel")) press(find(".update-panel header .toolbtn"));
    return press(find(".update-toast .actions .primary"));
  },

  /** Presses Restart now. The answer comes before the app ends. */
  updateRestart() {
    const button = find(".update-toast .actions .primary");
    if (!button) return false;
    setTimeout(() => button.click(), 100);
    return true;
  },

  updateState() {
    const { state, error, settings } = window.traceCheck.stores().useUpdates;
    return {
      state,
      error,
      settings,
      status: text(find("[data-testid=update-status]")),
      notice: text(find(".update-toast")),
      panelError: text(find(".update-panel .bad")),
    };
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
