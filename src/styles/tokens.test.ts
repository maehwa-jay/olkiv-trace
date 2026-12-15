import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

/** Reads the first `:root` block, ignoring case, quote style and spacing. */
function rootTokens(path: string): Record<string, string> {
  const block = /:root\s*\{([^}]*)\}/.exec(readFileSync(path, "utf8"))?.[1] ?? "";
  return Object.fromEntries(
    block
      .split(";")
      .map((line) => line.trim())
      .filter(Boolean)
      .map((line) => {
        const colon = line.indexOf(":");
        const value = line.slice(colon + 1).replace(/["']/g, "'").replace(/,\s+/g, ",");
        return [line.slice(0, colon).trim(), value.trim().toLowerCase()];
      }),
  );
}

test("tokens equal the approved design", () => {
  const approved = rootTokens("design/OLKIV_TRACE_Studio.html");
  expect(Object.keys(approved).length).toBeGreaterThan(10);
  expect(rootTokens("src/styles/tokens.css")).toEqual(approved);
});
