import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { applyLayout, exportLayout, loadActions, planLayout, validateLayout } from "../deck-layout.mjs";

const SCRIPT = fileURLToPath(new URL("../deck-layout.mjs", import.meta.url));
const actions = loadActions(fileURLToPath(new URL("../../packages/plugin/io.gamov.lcars.sdPlugin/manifest.json", import.meta.url)));

const lcars = (name, settings = {}) => ({ ActionID: `id-${name}`, Name: name, Settings: settings, State: 0, States: [{ OutlineThickness: 2 }], UUID: `io.gamov.lcars.${name}` });
const foreign = { ActionID: "id-page", Name: "Previous Page", Settings: {}, UUID: "com.elgato.streamdeck.page.previous" };

/** A Stream Deck + with an LCARS page and a page of the operator's own. */
function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "deck-layout-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const profiles = path.join(root, "ProfilesV3");
  const write = (rel, value) => {
    const file = path.join(profiles, "PROF.sdProfile", rel);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, JSON.stringify(value));
    return file;
  };
  write("manifest.json", { Device: { Model: "20GBD9901", UUID: "serial" }, Name: "Default Profile" });
  const page = write("Profiles/AAAA/manifest.json", {
    Controllers: [
      { Actions: { "1,0": lcars("inbox", { slotIndex: "1" }), "0,0": lcars("inbox", { slotIndex: "0" }), "3,1": foreign }, Type: "Keypad" },
      { Actions: { "0,0": lcars("dial.scroll") }, Type: "Encoder" },
    ],
    Icon: "",
    Name: "LCARS",
  });
  write("Profiles/BBBB/manifest.json", { Controllers: [{ Actions: { "0,0": lcars("inbox") }, Type: "Keypad" }], Name: "Home" });
  return { root, profiles, page, backups: path.join(root, "backups") };
}

function fakeApp({ running = true, onQuit = () => {} } = {}) {
  const calls = [];
  const quit = async () => {
    calls.push("quit");
    onQuit();
  };
  return { calls, running: () => running, quit, launch: () => calls.push("launch") };
}
const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));

test("export takes only LCARS keys, only from LCARS pages, in reading order", (t) => {
  const { profiles } = fixture(t);
  const layout = exportLayout(profiles);
  assert.deepEqual(layout, {
    version: 1,
    pages: [
      {
        name: "LCARS",
        model: "20GBD9901",
        profile: "PROF",
        page: "AAAA",
        keys: { "0,0": { action: "inbox", settings: { slotIndex: "0" } }, "1,0": { action: "inbox", settings: { slotIndex: "1" } } },
        dials: { "0,0": { action: "dial.scroll", settings: {} } },
      },
    ],
  });
  assert.deepEqual(Object.keys(layout.pages[0].keys), ["0,0", "1,0"]);
});

test("applying a fresh export changes nothing and leaves the app alone", async (t) => {
  const f = fixture(t);
  const before = fs.readFileSync(f.page, "utf8");
  const app = fakeApp();
  const result = await applyLayout({ ...f, layout: exportLayout(f.profiles), actions, app });
  assert.deepEqual(result, { plans: [], backup: null });
  assert.deepEqual(app.calls, []);
  assert.equal(fs.readFileSync(f.page, "utf8"), before);
});

test("apply adds, retunes and removes LCARS keys and keeps the rest", async (t) => {
  const f = fixture(t);
  const before = fs.readFileSync(f.page, "utf8");
  const layout = exportLayout(f.profiles);
  layout.pages[0].keys = { "0,0": { action: "inbox", settings: { slotIndex: "7" } }, "2,1": { action: "stop-all" } };
  layout.pages[0].dials["1,0"] = { action: "dial.pane" };
  const app = fakeApp();
  const { plans, backup } = await applyLayout({ ...f, layout, actions, app });
  assert.equal(plans[0].changes.length, 4);
  assert.deepEqual(app.calls, ["quit", "launch"]);
  const [keypad, encoder] = read(f.page).Controllers;
  assert.deepEqual(Object.keys(keypad.Actions).sort(), ["0,0", "2,1", "3,1"]);
  assert.equal(keypad.Actions["0,0"].ActionID, "id-inbox");
  assert.equal(keypad.Actions["0,0"].Settings.slotIndex, "7");
  assert.equal(keypad.Actions["2,1"].UUID, "io.gamov.lcars.stop-all");
  assert.deepEqual(keypad.Actions["3,1"], foreign);
  assert.deepEqual(encoder.Actions["1,0"].Encoder, {});
  assert.equal(fs.readFileSync(path.join(backup, "PROF.sdProfile/Profiles/AAAA/manifest.json"), "utf8"), before);
});

test("what the app saves while quitting is kept", async (t) => {
  const f = fixture(t);
  const layout = exportLayout(f.profiles);
  layout.pages[0].keys["2,0"] = { action: "mute-bell" };
  const onQuit = () => {
    const page = read(f.page);
    page.Controllers[0].Actions["3,0"] = foreign;
    fs.writeFileSync(f.page, JSON.stringify(page));
  };
  await applyLayout({ ...f, layout, actions, app: fakeApp({ onQuit }) });
  assert.deepEqual(read(f.page).Controllers[0].Actions["3,0"], foreign);
});

test("a stopped app is not launched", async (t) => {
  const f = fixture(t);
  const layout = exportLayout(f.profiles);
  layout.pages[0].keys = {};
  const app = fakeApp({ running: false });
  await applyLayout({ ...f, layout, actions, app });
  assert.deepEqual(app.calls, []);
  assert.deepEqual(read(f.page).Controllers[0].Actions, { "3,1": foreign });
});

test("an app that will not quit leaves the pages alone", async (t) => {
  const f = fixture(t);
  const before = fs.readFileSync(f.page, "utf8");
  const layout = exportLayout(f.profiles);
  layout.pages[0].keys = {};
  const onQuit = () => {
    throw new Error("did not quit");
  };
  await assert.rejects(applyLayout({ ...f, layout, actions, app: fakeApp({ onQuit }) }), /did not quit/);
  assert.equal(fs.readFileSync(f.page, "utf8"), before);
  assert.equal(fs.existsSync(f.backups), false);
});

test("the app comes back and the page survives when the backup fails", async (t) => {
  const f = fixture(t);
  const before = fs.readFileSync(f.page, "utf8");
  const layout = exportLayout(f.profiles);
  layout.pages[0].keys = {};
  fs.writeFileSync(f.backups, "a file where the backup folder goes");
  const app = fakeApp();
  await assert.rejects(applyLayout({ ...f, layout, actions, app }), (e) => e.path?.startsWith(f.backups));
  assert.deepEqual(app.calls, ["quit", "launch"]);
  assert.equal(fs.readFileSync(f.page, "utf8"), before);
});

test("refuses the operator's own page, another plugin's key, a missing page and a wrong model", (t) => {
  const { profiles } = fixture(t);
  const edit = (change) => {
    const layout = exportLayout(profiles);
    change(layout.pages[0]);
    return () => planLayout(layout, profiles, actions);
  };
  assert.throws(edit((p) => (p.page = "BBBB")), /not named LCARS/);
  assert.throws(edit((p) => (p.keys["3,1"] = { action: "inbox" })), /"Previous Page" from another plugin/);
  assert.throws(edit((p) => (p.page = "CCCC")), /does not exist/);
  const wrongModel = (p) => {
    p.model = "20GAT9901";
    delete p.dials;
  };
  assert.throws(edit(wrongModel), /for model 20GBD9901/);
});

test("a bad file reports every problem", () => {
  const page = {
    profile: "P",
    page: "A",
    model: "20GBD9901",
    keys: { "4,0": { action: "inbox" }, "0,0": { action: "warp" }, "1,0": { action: "dial.scroll" }, "2,0": { action: "inbox", settings: [] } },
    dials: { "0,0": { action: "inbox" } },
  };
  const pages = [page, { ...page, keys: {}, dials: {} }, { profile: "P", page: "B", model: "?" }, {}];
  assert.throws(
    () => validateLayout({ version: 1, pages }, actions),
    (e) => {
      for (const want of [/"4,0".* outside/, /unknown action "warp"/, /dial.scroll does not go on keys/, /settings is not an object/, /inbox does not go on dials/, /repeats page A/, /unknown model/, /needs "profile"/]) assert.match(e.message, want);
      return true;
    },
  );
  assert.throws(() => validateLayout({ version: 2, pages: [] }, actions), /"version": 1/);
});

test("the command line exports once, diffs, and rejects misuse", (t) => {
  const { root, profiles, page } = fixture(t);
  const before = fs.readFileSync(page, "utf8");
  const file = path.join(root, "config/decks.json");
  const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args, "--file", file, "--profiles", profiles], { encoding: "utf8" });
  const early = run("diff");
  assert.equal(early.status, 1);
  assert.match(early.stderr, /deck-export/);
  assert.equal(run("export").status, 0);
  const original = read(file);
  const fresh = run("diff");
  assert.equal(fresh.status, 0, fresh.stderr);
  assert.match(fresh.stdout, /decks match the file/);
  const layout = structuredClone(original);
  layout.pages[0].keys["2,0"] = { action: "dictate" };
  fs.writeFileSync(file, JSON.stringify(layout));
  assert.equal(run("export").status, 1);
  const changed = run("diff");
  assert.equal(changed.status, 0, changed.stderr);
  assert.match(changed.stdout, /keys 2,0: add dictate/);
  assert.deepEqual(read(file), layout);
  assert.equal(fs.readFileSync(page, "utf8"), before);
  assert.equal(run("export", "--force").status, 0);
  assert.deepEqual(read(file), original);
  assert.equal(run("warp").status, 2);
  assert.equal(run("diff", "--nope").status, 2);
});
