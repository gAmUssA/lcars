import { expect, test } from "vitest";
import { pane } from "../test/pane";
import manifest from "../../io.gamov.lcars.sdPlugin/manifest.json";
import { createFleetStore } from "../core/store";
import { busyPanes, GLOBAL_UUIDS, StopAllAction } from "./global-keys";
import type { FleetView } from "../ops/types";

test("every global key uuid is in the manifest as a Keypad action", () => {
  const uuids = manifest.Actions.filter((a) => a.Controllers.includes("Keypad")).map((a) => a.UUID);
  for (const uuid of Object.values(GLOBAL_UUIDS)) expect(uuids).toContain(uuid);
});

test("busy panes are the working and blocked ones", () => {
  const keys = [
    pane("h/p1", { state: "working" }), pane("h/p2", { state: "idle" }),
    pane("h/p3", { state: "blocked" }), pane("h/p4", { state: "unknown" }),
  ];
  expect(busyPanes(keys).map((k) => k.id)).toEqual(["h/p1", "h/p3"]);
});

test("stop all needs two presses and then interrupts every busy agent", async () => {
  const store = createFleetStore();
  const view: FleetView = {
    workspaces: [], sessions: [],
    panes: [pane("h/p1", { state: "working" }), pane("h/p2", { state: "idle" }), pane("h/p3", { state: "blocked" })],
  };
  store.setView(view);
  const sent: [string, string[]][] = [];
  const ops = { focus: async () => false, scroll: async () => 0, prompt: async () => {}, sendKeys: async (id: string, keys: string[]) => { sent.push([id, keys]); }, focusWorkspace: async () => false };
  let t = 0;
  const action = new StopAllAction(store, ops, () => t);
  const ev = { action: { showAlert: async () => {} } } as never;
  await action.onKeyDown(ev);
  expect(action.trigger.isArmed()).toBe(true);
  expect(sent).toEqual([]);
  t = 1000;
  await action.onKeyDown(ev);
  expect(sent).toEqual([
    ["h/p1", ["esc"]],
    ["h/p3", ["esc"]],
  ]);
  expect(action.trigger.isArmed()).toBe(false);
});
