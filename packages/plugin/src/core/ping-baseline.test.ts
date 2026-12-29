import { expect, test } from "vitest";
import { pane } from "../test/pane";
import { advance, EMPTY_BASELINE } from "./ping-baseline";
import { keyedPanes } from "./store";
import type { FleetView, Pane } from "../ops/types";

const session = (name: string, connected: boolean) => ({ name, source: "herdr" as const, machine: null, local: false, connected, version: null, protocol: null, error: null, updated_at_ms: 0 });
function frame(sessions: FleetView["sessions"], panes: Pane[]): [FleetView, Pane[]] {
  const view = { sessions, panes, workspaces: [] };
  return [view, keyedPanes(view)];
}

test("a remote session's backlog arrives after its Connected frame and does not ping", () => {
  const sessions = [session("studio", true), session("mini", true)];
  const local = pane("studio/p1");
  const backlog = pane("mini/p1", { state: "blocked" });
  const shell = pane("mini/p1", { agent: null });
  const connected = advance(EMPTY_BASELINE, ...frame(sessions, [local, shell]));
  const snapshot = advance(connected.next, ...frame(sessions, [local, backlog]));
  expect(snapshot.flips).toEqual([]);
  const added = pane("mini/p2", { state: "blocked" });
  const update = advance(snapshot.next, ...frame(sessions, [local, backlog, added]));
  expect(update.flips.map((f) => f.pane.id)).toEqual(["mini/p2"]);
});

test("a session that drops and returns is treated as a backlog again", () => {
  const online = [session("mini", true)];
  const idle = pane("mini/p1");
  const seeded = advance(EMPTY_BASELINE, ...frame(online, [idle]));
  const dropped = advance(seeded.next, ...frame([session("mini", false)], [idle]));
  const connected = advance(dropped.next, ...frame(online, []));
  const snapshot = advance(connected.next, ...frame(online, [pane("mini/p1", { state: "blocked" })]));
  expect(snapshot.flips).toEqual([]);
});

test("ordinary transitions on a seeded session still ping", () => {
  const sessions = [session("studio", true)];
  const working = ["studio/p1", "studio/p2"].map((id) => pane(id, { state: "working" }));
  const seeded = advance(EMPTY_BASELINE, ...frame(sessions, working));
  const idle = pane("studio/p1");
  const shell = pane("studio/p2", { agent: null });
  const update = advance(seeded.next, ...frame(sessions, [idle, shell]));
  expect(update.flips).toEqual([{ kind: "done", pane: idle }]);
});
