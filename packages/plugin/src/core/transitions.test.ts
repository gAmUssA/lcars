import { expect, test } from "vitest";
import { pane } from "../test/pane";
import { bannerRings, detectFlips } from "./transitions";

test("entering blocked and finishing a turn ping once, unchanged states stay quiet", () => {
  const unchanged = () => [
    pane("h/p3", { state: "blocked" }),
    pane("h/p4", { state: "working" }),
    pane("h/p5", { state: "idle" }),
  ];
  const prev = [
    pane("h/p1", { state: "working" }), pane("h/p2", { state: "idle" }),
    ...unchanged(), pane("h/p6", { state: "working" }),
  ];
  const next = [
    pane("h/p1", { state: "idle" }), pane("h/p2", { state: "blocked" }),
    ...unchanged(), pane("h/p6", { state: "done" }),
  ];
  expect(detectFlips(prev, next).map((f) => [f.pane.id, f.kind])).toEqual([
    ["h/p1", "done"],
    ["h/p2", "blocked"],
    ["h/p6", "done"],
  ]);
});

test("a newly seen pane pings only when blocked", () => {
  const next = [pane("h/p1", { state: "idle" }), pane("h/p2", { state: "blocked" })];
  expect(detectFlips([], next).map((f) => f.pane.id)).toEqual(["h/p2"]);
});

test("a sounding banner takes blocked and done; the bell keeps watched turns", () => {
  const prev = ["h/p1", "h/p2", "h/p3"].map((id) => pane(id, { state: "working" }));
  const flips = detectFlips(prev, [
    pane("h/p1", { state: "blocked" }), pane("h/p2", { state: "done" }), pane("h/p3", { state: "idle" }),
  ]);
  expect(flips.map((f) => bannerRings(f, true))).toEqual([true, true, false]);
  expect(flips.map((f) => bannerRings(f, false))).toEqual([false, false, false]);
});
