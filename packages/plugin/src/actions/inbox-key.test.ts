import { expect, test, vi } from "vitest";
import { INBOX_KEY_UUID, InboxKeyAction, pagedSizeOf, slotConfig, wallSizeOf } from "./inbox-key";
import { pane } from "../test/pane";
import { createFleetStore } from "../core/store";
import manifest from "../../io.gamov.lcars.sdPlugin/manifest.json";

test("slot settings default to slot 0, title labels, paged layout", () => {
  expect(slotConfig({})).toEqual({ slot: 0, display: "title", layout: "paged" });
});

test("slot index accepts the string the property inspector sends", () => {
  expect(slotConfig({ slotIndex: "3", display: "project" })).toEqual({ slot: 3, display: "project", layout: "paged" });
  expect(slotConfig({ slotIndex: 7, layout: "wall" })).toEqual({ slot: 7, display: "title", layout: "wall" });
  expect(slotConfig({ layout: "sideways" as never }).layout).toBe("paged");
});

test("garbage slot values fall back to slot 0", () => {
  expect(slotConfig({ slotIndex: "seven" }).slot).toBe(0);
  expect(slotConfig({ slotIndex: -2 }).slot).toBe(0);
  expect(slotConfig({ slotIndex: 2.9 }).slot).toBe(2);
});

function fakeOps(revealed = false) {
  return {
    focus: vi.fn(async () => revealed),
    sendKeys: vi.fn(async () => {}),
    scroll: async () => 0,
    prompt: async () => {},
    focusWorkspace: async () => false,
  };
}

test("a press acts on the pane shown at key down, even if the deck reorders during the hold", async () => {
  const store = createFleetStore();
  const blocked = pane("mini/w7:p1", { state: "blocked", updated_at_ms: 1 });
  const idle = pane("studio/w1:p1", { updated_at_ms: 2 });
  let now = 1000;
  const ops = fakeOps();
  const action = new InboxKeyAction(store, ops, { activate: async () => {} }, () => now);
  const alerts: string[] = [];
  const ev = (settings: object) => ({ action: { id: "k1", device: { id: "d1" }, showAlert: async () => { alerts.push("alert"); }, showOk: async () => {} }, payload: { settings } }) as never;
  const other = pane("studio/w1:p9", { state: "blocked", updated_at_ms: 3 });
  for (const ms of [400, 500]) {
    store.setView({ workspaces: [], sessions: [], panes: [blocked, idle] });
    ops.sendKeys.mockClear();
    action.onKeyDown(ev({ slotIndex: "0" }));
    // Another agent blocks and sorts first during the hold.
    store.setView({ workspaces: [], sessions: [], panes: [other, { ...blocked }, idle] });
    now += ms;
    expect(ops.sendKeys).not.toHaveBeenCalled();
    await action.onKeyUp(ev({ slotIndex: "0" }));
    expect(ops.sendKeys.mock.calls).toEqual([["mini/w7:p1", ["enter"]]]);
    expect(ops.focus).not.toHaveBeenCalled();
  }
  // If the pressed pane vanished, nothing is sent and the key alerts.
  action.onKeyDown(ev({ slotIndex: "1" }));
  store.setView({ workspaces: [], sessions: [], panes: [idle] });
  now += 500;
  await action.onKeyUp(ev({ slotIndex: "1" }));
  expect(ops.sendKeys).toHaveBeenCalledTimes(1);
  expect(alerts).toEqual(["alert"]);
});

test("conn confirms only blocked panes", async () => {
  const ops = fakeOps();
  const action = new InboxKeyAction(createFleetStore(), ops, { activate: async () => {} });
  const feedback: string[] = [];
  const ui = { showAlert: async () => { feedback.push("alert"); }, showOk: async () => { feedback.push("ok"); } };
  await action.conn({ id: "h/p1", state: "working" }, ui);
  expect(ops.sendKeys).not.toHaveBeenCalled();
  await action.conn({ id: "h/p2", state: "blocked" }, ui);
  expect(ops.sendKeys.mock.calls).toEqual([["h/p2", ["enter"]]]);
  expect(feedback).toEqual(["alert", "ok"]);
});

test("a tap only focuses and raises the terminal if needed, even at 399 ms", async () => {
  const store = createFleetStore();
  const ev = { action: { id: "k1", device: { id: "d1" }, showAlert: async () => {}, showOk: async () => {} }, payload: { settings: { slotIndex: "0" } } } as never;
  for (const [state, ms, revealed] of [
    ["idle", 0, true], ["idle", 0, false],
    ["blocked", 399, true], ["blocked", 399, false],
  ] as const) {
    const shown = pane("studio/w1:p1", { state });
    store.setView({ workspaces: [], sessions: [], panes: [shown] });
    let now = 0;
    const ops = fakeOps(revealed);
    const activate = vi.fn(async () => {});
    const action = new InboxKeyAction(store, ops, { activate }, () => now);
    action.onKeyDown(ev);
    now += ms;
    await action.onKeyUp(ev);
    expect(ops.focus.mock.calls).toEqual([[shown.id]]);
    expect(ops.sendKeys).not.toHaveBeenCalled();
    expect(activate).toHaveBeenCalledTimes(revealed ? 0 : 1);
  }
});

test("a deck's wall size is its highest wall slot plus one, other decks and paged keys aside", () => {
  const configs = [
    { slot: 0, layout: "wall" as const, device: "xl" },
    { slot: 15, layout: "wall" as const, device: "xl" },
    { slot: 5, layout: "wall" as const, device: "mk2" },
    { slot: 7, layout: "paged" as const, device: "plus" },
  ];
  expect(wallSizeOf(configs, "xl")).toBe(16);
  expect(wallSizeOf(configs, "mk2")).toBe(6);
  expect(wallSizeOf(configs, "plus")).toBe(0);
});

test("the paged size is the highest paged slot plus one, wall keys aside", () => {
  expect(pagedSizeOf([{ slot: 0, layout: "paged" }, { slot: 6, layout: "paged" }, { slot: 15, layout: "wall" }])).toBe(7);
  expect(pagedSizeOf([{ slot: 3, layout: "wall" }])).toBe(0);
});

test("action uuid matches the manifest", () => {
  expect(manifest.Actions.map((a) => a.UUID)).toContain(INBOX_KEY_UUID);
});
