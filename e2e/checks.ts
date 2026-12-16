import { expect } from "@playwright/test";
import type { Page, TestInfo } from "@playwright/test";
import en from "../src/locales/en.json" with { type: "json" };
import ko from "../src/locales/ko.json" with { type: "json" };

/** Also for violations of the content security policy, which the console reports. */
export function failOnErrors(page: Page) {
  page.on("console", (message) => {
    if (message.type() === "error") throw new Error(message.text());
  });
  page.on("pageerror", (error) => {
    throw error;
  });
}

/** Saved only on request, so that a test run does not change the evidence. */
export async function screenshot(page: Page, info: TestInfo, name: string) {
  const dir = process.env.TRACE_SCREENSHOTS;
  if (dir) await page.screenshot({ path: `${dir}/${name}-${info.project.name}.png` });
}

/** Every primary control is fully inside the window and shows its whole label. */
export async function expectNoClippedControls(page: Page) {
  const clipped = await page.evaluate(() => {
    const controls = document.querySelectorAll<HTMLElement>(
      ".toolbar :is(button, input, select, .live), .nav button, .panelhead :is(button, input), .packets th, .stat, .probe-forms :is(button, input), .approval :is(button, input), .generator .control, .sending button, .modes button, select.language, .results-head button, .actions button",
    );
    const problems: string[] = [];
    const text = document.createElement("canvas").getContext("2d")!;
    for (const element of controls) {
      const name = element.getAttribute("aria-label") ?? element.textContent ?? "";
      const box = element.getBoundingClientRect();
      const inside =
        box.width > 0 &&
        box.left >= 0 &&
        box.top >= 0 &&
        box.right <= innerWidth &&
        box.bottom <= innerHeight;
      const heading = element.tagName === "TH";
      // A narrow packet table scrolls sideways, so its headings may be out of sight.
      if (!inside && !heading) problems.push(`${name} is outside the window`);
      if (element.scrollWidth > element.clientWidth + 1) problems.push(`${name} is cut off`);
      const style = getComputedStyle(element);
      if (element instanceof HTMLSelectElement) {
        text.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
        const room =
          element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
        const label = element.selectedOptions[0]!.label;
        if (text.measureText(label).width > room) problems.push(`${label} is cut off`);
      }
      const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
      if (heading ? box.height < 29 : !element.contains(hit)) {
        problems.push(`${name} is covered or too low`);
      }
    }
    const { scrollWidth, scrollHeight } = document.documentElement;
    if (scrollWidth > innerWidth || scrollHeight > innerHeight) problems.push("the page overflows");
    return { count: controls.length, problems };
  });
  expect(clipped.count).toBeGreaterThan(20);
  expect(clipped.problems).toEqual([]);
}

/** Every value in the matching cells is readable without a tooltip. */
export async function expectWholeCells(page: Page, selector: string) {
  const cells = page.locator(`${selector} td`);
  expect(await cells.count()).toBeGreaterThan(0);
  const cut = await cells.evaluateAll((all) =>
    all.filter((cell) => cell.scrollWidth > cell.clientWidth).map((cell) => cell.textContent),
  );
  expect(cut).toEqual([]);
}

/**
 * Texts on the page, also in tooltips, that are the English version of a message. Messages
 * with values in them are found by their words around the values.
 */
export const englishLeft = (page: Page) =>
  page.evaluate(
    (messages) => {
      const english = new Set(messages);
      const patterns = messages
        .filter((text) => text.includes("{") && /[a-z]{4,}/i.test(text.replace(/\{\w+\}/g, "")))
        .map((text) => {
          const parts = text.split(/\{\w+\}/);
          return new RegExp(
            `^${parts.map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join(".*")}$`,
          );
        });
      const seen: string[] = [];
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) seen.push(walker.currentNode.textContent!);
      for (const element of document.querySelectorAll("[title], [aria-label], [placeholder]")) {
        for (const name of ["title", "aria-label", "placeholder"]) {
          seen.push(element.getAttribute(name) ?? "");
        }
      }
      return seen
        .map((text) => text.trim())
        .filter((text) => english.has(text) || patterns.some((pattern) => pattern.test(text)));
    },
    Object.entries(en)
      .filter(([key, text]) => ko[key as keyof typeof ko] !== text)
      .map(([, text]) => text),
  );

/**
 * Every control that can be used is reached with the Tab key and shows the focus. Returns
 * their number.
 */
export async function expectFocusEverywhere(page: Page, screen: string): Promise<number> {
  const expected = await page.evaluate(() => {
    (document.activeElement as HTMLElement).blur();
    for (const old of document.querySelectorAll<HTMLElement>("[data-order]")) {
      delete old.dataset.order;
    }
    const all = document.querySelectorAll<HTMLElement>("button, input, select, a, [tabindex]");
    const usable = [...all].filter(
      (element) =>
        !element.matches(":disabled") &&
        element.tabIndex >= 0 &&
        element.getBoundingClientRect().width > 0,
    );
    usable.forEach((element, index) => (element.dataset.order = String(index)));
    return usable.length;
  });
  const reached = new Set<string>();
  for (let step = 0; step < expected + 5 && reached.size < expected; step++) {
    await page.keyboard.press("Tab");
    const focused = await page.evaluate(() => {
      const element = document.activeElement as HTMLElement;
      const visible = (shown: Element) => {
        const style = getComputedStyle(shown);
        return style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 1;
      };
      // The packet filter shows the focus on its frame, a splitter by its colour.
      const frame = element.closest(".filter");
      const splitter =
        element.matches(".splitter") &&
        getComputedStyle(element).backgroundColor === "rgb(114, 229, 190)";
      return {
        order: element.dataset.order,
        name: element.getAttribute("aria-label") ?? element.textContent,
        shown:
          visible(element) ||
          splitter ||
          (frame !== null && getComputedStyle(frame).borderColor === "rgb(114, 229, 190)"),
      };
    });
    if (focused.order === undefined) continue;
    expect(focused.shown, `${screen}: focus on ${focused.name}`).toBe(true);
    reached.add(focused.order);
  }
  expect(reached.size, screen).toBe(expected);
  return expected;
}
