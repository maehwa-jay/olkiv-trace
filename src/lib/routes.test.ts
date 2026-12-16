import { beforeEach, expect, test, vi } from "vitest";
import { lookupRoute, readNeighbors, readRoutes } from "./api";
import { neighbors, routeAnswers, routeErrors, routes } from "./contracts.samples";
import type { RouteAnswer, RouteError } from "./contracts";
import { routeErrorText } from "./errors";
import { initialRoutes, isDefaultRoute, useRoutes } from "./routes";

vi.mock("./api", () => ({ lookupRoute: vi.fn(), readNeighbors: vi.fn(), readRoutes: vi.fn() }));

const store = () => useRoutes.getState();

beforeEach(() => {
  vi.resetAllMocks();
  useRoutes.setState(initialRoutes);
});

test("both tables are read once, and a failed one is not an empty one", async () => {
  vi.mocked(readRoutes).mockResolvedValueOnce(routes);
  vi.mocked(readNeighbors).mockRejectedValueOnce(routeErrors[1]);
  await Promise.all([store().refresh(), store().refresh()]);
  expect(readRoutes).toHaveBeenCalledTimes(1);
  expect(store().routes).toMatchObject({ rows: routes, error: null });
  expect(store().neighbors).toMatchObject({ rows: null, error: routeErrors[1] });

  // A later failure does not leave the old rows on the screen as if they were current.
  vi.mocked(readRoutes).mockRejectedValueOnce(routeErrors[2]);
  vi.mocked(readNeighbors).mockResolvedValueOnce(neighbors);
  await store().refresh();
  expect(store().routes).toMatchObject({ rows: null, error: routeErrors[2] });
  expect(store().neighbors).toMatchObject({ rows: neighbors, error: null });
  expect(store().reading).toBe(false);
});

test("an answer to an address that was edited meanwhile is dropped", async () => {
  let answer = (_: RouteAnswer) => {};
  vi.mocked(lookupRoute).mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
  store().edit("192.0.2.1");
  const asked = store().lookup();
  store().edit("2.0.0.5");
  answer(routeAnswers[0]!);
  await asked;
  expect(store()).toMatchObject({ answer: null, lookupError: null });

  vi.mocked(lookupRoute).mockResolvedValueOnce(routeAnswers[1]!);
  await store().lookup();
  expect(lookupRoute).toHaveBeenLastCalledWith("2.0.0.5");
  expect(store().answer?.value).toEqual(routeAnswers[1]);

  vi.mocked(lookupRoute).mockRejectedValueOnce(routeErrors[0]);
  await store().lookup();
  expect(store()).toMatchObject({ answer: null, lookupError: routeErrors[0] });
});

test("only 0.0.0.0/0 is a default route", () => {
  expect(routes.filter(isDefaultRoute)).toEqual(routes.slice(0, 2));
  expect(isDefaultRoute({ ...routes[0]!, prefix: null })).toBe(false);
  expect(isDefaultRoute({ ...routes[0]!, prefix: 8 })).toBe(false);
});

test("every route error has a complete sentence", () => {
  for (const error of routeErrors as RouteError[]) {
    expect(routeErrorText(error)).toMatch(/^[A-Za-z][^{}]*\.$/);
  }
});
