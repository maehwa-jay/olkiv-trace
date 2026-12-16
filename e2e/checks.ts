import { expect } from "@playwright/test";
import type { Page, TestInfo } from "@playwright/test";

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
