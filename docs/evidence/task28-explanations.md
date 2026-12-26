# Task 28 — one-line explanations (addendum V9)

Date: 2026-12-26. MOCK UI (fake native side), Chromium at 1440x900 and 1280x800.

| What | Result |
|---|---|
| Capture, diagnostics, test generator and sessions headings | New or clearer one-line text in Korean and English. The capture text names Free-D camera tracking data (position, lens) and XR use |
| Network screen | The heading text now follows the open tab: device search, ping & TCP (mentions SSH on 22 or a moved port), routes & ARP, snapshots, IP settings, secondary IP, UDP relay, profiles. The general network description was removed; the IP settings and secondary IP texts still say that a change needs confirmation |
| Layout | A separate row under the tabs was tried first. It wrapped to two lines and pushed the approval buttons of a range scan below the window at 1280x800 (caught by `e2e/network.spec.ts`). Moving the text into the heading costs no height |
| `e2e/explanations.spec.ts` | Each text is shown, matches the translation and takes one line on screen, at both sizes and in both languages; no clipped control. 6 tests pass |
| `npx playwright test` | 276 passed |
| `npm test` | 137 passed (the language test checks that every key exists in both languages) |

Screenshots: `docs/evidence/task28/`.
