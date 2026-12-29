#!/usr/bin/env node
// Keeps the LCARS keys on Stream Deck pages in a file (ADR 0006).
//
//   deck-layout.mjs export [--force]   write the layout file from the current pages
//   deck-layout.mjs diff               list what apply would change; writes nothing
//   deck-layout.mjs apply              back up, quit Stream Deck, write, relaunch
//
// Options: --file PATH (default ~/.config/ops/decks.json), --profiles DIR,
// --backups DIR. Results go to stdout, diagnostics to stderr.
// Exit: 0 done or nothing to do, 1 refused or failed, 2 misuse.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual, parseArgs } from "node:util";

const PLUGIN_UUID = "io.gamov.lcars";
const PREFIX = `${PLUGIN_UUID}.`;
export const LAYOUT_VERSION = 1;

/** Columns and rows of keys, and dials, by Elgato model id. */
const MODELS = {
  "20GAT9901": { name: "Stream Deck XL", keys: [8, 4], dials: 0 },
  "20GAA9902": { name: "Stream Deck MK.2", keys: [5, 3], dials: 0 },
  "20GBD9901": { name: "Stream Deck +", keys: [4, 2], dials: 4 },
};
const KINDS = { keys: "Keypad", dials: "Encoder" };

const isRecord = (v) => typeof v === "object" && v !== null && !Array.isArray(v);
const isLcars = (action) => typeof action?.UUID === "string" && action.UUID.startsWith(PREFIX);
const isLcarsPage = (page) => /^LCARS\b/.test(page.Name ?? "");

function readJson(file) {
  const text = fs.readFileSync(file, "utf8");
  try {
    return JSON.parse(text);
  } catch (e) {
    throw new Error(`${file} is not valid JSON: ${e.message}`);
  }
}

/** The plugin's actions by short name (`inbox`, `dial.scroll`), from its manifest. */
export function loadActions(manifestFile) {
  const manifest = readJson(manifestFile);
  return {
    version: manifest.Version,
    byName: new Map(manifest.Actions.map((a) => [a.UUID.slice(PREFIX.length), { name: a.Name, uuid: a.UUID, controllers: a.Controllers }])),
  };
}

/** Every page of every deck profile under `profiles`. */
function readPages(profiles) {
  const pages = [];
  for (const dir of fs.readdirSync(profiles).filter((d) => d.endsWith(".sdProfile")).sort()) {
    const top = path.join(profiles, dir, "manifest.json");
    const pagesDir = path.join(profiles, dir, "Profiles");
    if (!fs.existsSync(top) || !fs.existsSync(pagesDir)) continue;
    const model = readJson(top).Device?.Model ?? "";
    for (const id of fs.readdirSync(pagesDir).sort()) {
      const file = path.join(pagesDir, id, "manifest.json");
      if (!fs.existsSync(file)) continue;
      pages.push({ profile: path.basename(dir, ".sdProfile"), id, model, file, manifest: readJson(file) });
    }
  }
  return pages;
}

function actionsOf(manifest, kind) {
  return manifest.Controllers?.find((c) => c.Type === KINDS[kind])?.Actions ?? {};
}

/** "col,row" sorted in reading order. */
function readingOrder(a, b) {
  const [ac, ar] = a.split(",").map(Number);
  const [bc, br] = b.split(",").map(Number);
  return ar - br || ac - bc;
}

export function exportLayout(profiles) {
  const pages = [];
  for (const page of readPages(profiles)) {
    if (!isLcarsPage(page.manifest)) continue;
    const entry = { name: page.manifest.Name, model: page.model, profile: page.profile, page: page.id };
    for (const kind of Object.keys(KINDS)) {
      const actions = actionsOf(page.manifest, kind);
      const mine = Object.keys(actions).filter((pos) => isLcars(actions[pos])).sort(readingOrder);
      if (kind === "dials" && mine.length === 0) continue;
      entry[kind] = Object.fromEntries(mine.map((pos) => [pos, { action: actions[pos].UUID.slice(PREFIX.length), settings: actions[pos].Settings ?? {} }]));
    }
    pages.push(entry);
  }
  return { version: LAYOUT_VERSION, pages };
}

/** Throws with every problem in the file, so one run shows them all. */
export function validateLayout(layout, actions) {
  if (!isRecord(layout) || layout.version !== LAYOUT_VERSION || !Array.isArray(layout.pages)) {
    throw new Error(`the layout file needs "version": ${LAYOUT_VERSION} and a "pages" list`);
  }
  const problems = [];
  const seen = new Set();
  layout.pages.forEach((page, i) => {
    const at = `pages[${i}]`;
    if (!isRecord(page) || typeof page.profile !== "string" || typeof page.page !== "string") {
      problems.push(`${at} needs "profile" and "page" ids`);
      return;
    }
    const id = `${page.profile}/${page.page}`.toUpperCase();
    if (seen.has(id)) problems.push(`${at} repeats page ${page.page}`);
    seen.add(id);
    const model = MODELS[page.model];
    if (!model) {
      problems.push(`${at} has unknown model ${JSON.stringify(page.model)} (known: ${Object.keys(MODELS).join(", ")})`);
      return;
    }
    if (!isRecord(page.keys)) problems.push(`${at} needs "keys" (use {} for none)`);
    for (const kind of Object.keys(KINDS)) {
      const cells = page[kind] ?? {};
      if (!isRecord(cells)) {
        problems.push(`${at}.${kind} is not an object`);
        continue;
      }
      const [cols, rows] = kind === "keys" ? model.keys : [model.dials, 1];
      for (const [pos, cell] of Object.entries(cells)) {
        const where = `${at}.${kind}["${pos}"]`;
        const match = /^(0|[1-9]\d*),(0|[1-9]\d*)$/.exec(pos);
        if (!match || Number(match[1]) >= cols || Number(match[2]) >= rows) problems.push(`${where} is outside the ${model.name} (${cols}x${rows})`);
        const action = actions.byName.get(cell?.action);
        if (!action) problems.push(`${where} has unknown action ${JSON.stringify(cell?.action)} (known: ${[...actions.byName.keys()].join(", ")})`);
        else if (!action.controllers.includes(KINDS[kind])) problems.push(`${where}: ${cell.action} does not go on ${kind}`);
        if (cell?.settings !== undefined && !isRecord(cell.settings)) problems.push(`${where}.settings is not an object`);
      }
    }
  });
  if (problems.length > 0) throw new Error(problems.join("\n"));
}

function newAction(action, settings, kind, version) {
  return {
    ActionID: randomUUID(),
    ...(kind === "dials" ? { Encoder: {} } : {}),
    LinkedTitle: false,
    Name: action.name,
    Plugin: { Name: "LCARS", UUID: PLUGIN_UUID, Version: version },
    Settings: settings,
    State: 0,
    States: [{ FontFamily: "", FontStyle: "", FontUnderline: false, OutlineThickness: 2 }],
    UUID: action.uuid,
  };
}

/** What has to change, per page: `[{ file, id, name, manifest, changes }]`. Keys of other plugins stay as they are. */
export function planLayout(layout, profiles, actions) {
  validateLayout(layout, actions);
  const pages = readPages(profiles);
  const problems = [];
  const plans = [];
  for (const want of layout.pages) {
    const page = pages.find((p) => p.profile.toUpperCase() === want.profile.toUpperCase() && p.id.toUpperCase() === want.page.toUpperCase());
    const label = want.name ?? want.page;
    if (!page) problems.push(`${label}: page ${want.page} does not exist in profile ${want.profile}`);
    else if (!isLcarsPage(page.manifest)) problems.push(`${label}: page ${want.page} is not named LCARS, so it is not ours to write`);
    else if (page.model !== want.model) problems.push(`${label}: the profile is for model ${page.model}, the file says ${want.model}`);
    if (!page || !isLcarsPage(page.manifest) || page.model !== want.model) continue;

    const manifest = structuredClone(page.manifest);
    const changes = [];
    for (const kind of Object.keys(KINDS)) {
      const cells = want[kind] ?? {};
      const current = actionsOf(manifest, kind);
      for (const pos of [...new Set([...Object.keys(current), ...Object.keys(cells)])].sort(readingOrder)) {
        const have = current[pos];
        const cell = cells[pos];
        if (have && !isLcars(have)) {
          if (cell) problems.push(`${label}: ${kind} ${pos} holds "${have.Name}" from another plugin; clear it in the Stream Deck app first`);
          continue;
        }
        if (!cell) {
          delete current[pos];
          changes.push(`${kind} ${pos}: remove ${have.UUID.slice(PREFIX.length)}`);
          continue;
        }
        const action = actions.byName.get(cell.action);
        const settings = cell.settings ?? {};
        if (have?.UUID === action.uuid) {
          if (isDeepStrictEqual(have.Settings ?? {}, settings)) continue;
          changes.push(`${kind} ${pos}: ${cell.action} ${JSON.stringify(have.Settings ?? {})} -> ${JSON.stringify(settings)}`);
          have.Settings = settings;
          continue;
        }
        changes.push(`${kind} ${pos}: ${have ? `${have.UUID.slice(PREFIX.length)} -> ` : "add "}${cell.action} ${JSON.stringify(settings)}`);
        let controller = manifest.Controllers?.find((c) => c.Type === KINDS[kind]);
        if (!controller) {
          controller = { Actions: {}, Type: KINDS[kind] };
          manifest.Controllers = [...(manifest.Controllers ?? []), controller];
        }
        controller.Actions ??= {};
        controller.Actions[pos] = newAction(action, settings, kind, actions.version);
      }
    }
    if (changes.length > 0) plans.push({ file: page.file, id: page.id, name: page.manifest.Name, manifest, changes });
  }
  if (problems.length > 0) throw new Error(problems.join("\n"));
  return plans;
}

function writeAtomically(file, text) {
  const temp = `${file}.lcars-tmp`;
  fs.writeFileSync(temp, text);
  fs.renameSync(temp, file);
}

/**
 * Apply the layout. `app` is `{ running, quit, launch }`. The Stream Deck app
 * rewrites its pages when it quits, so the plan is made again after that.
 */
export async function applyLayout({ layout, profiles, actions, backups, app, now = new Date() }) {
  if (planLayout(layout, profiles, actions).length === 0) return { plans: [], backup: null };
  const wasRunning = app.running();
  if (wasRunning) await app.quit();
  try {
    const plans = planLayout(layout, profiles, actions);
    if (plans.length === 0) return { plans, backup: null };
    const backup = path.join(backups, now.toISOString().replace(/[:.]/g, "-"));
    for (const plan of plans) {
      const copy = path.join(backup, path.relative(profiles, plan.file));
      fs.mkdirSync(path.dirname(copy), { recursive: true });
      fs.copyFileSync(plan.file, copy);
    }
    for (const plan of plans) writeAtomically(plan.file, JSON.stringify(plan.manifest));
    if (planLayout(layout, profiles, actions).length > 0) throw new Error(`the pages do not match the file after writing; the old pages are in ${backup}`);
    return { plans, backup };
  } finally {
    if (wasRunning) app.launch();
  }
}

export function streamDeckApp() {
  const running = () => {
    try {
      execFileSync("/usr/bin/pgrep", ["-x", "Stream Deck"], { stdio: "ignore" });
      return true;
    } catch (e) {
      if (e.status === 1) return false;
      throw e;
    }
  };
  return {
    running,
    async quit() {
      try {
        execFileSync("/usr/bin/osascript", ["-e", 'quit app "Stream Deck"'], { stdio: "ignore", timeout: 20_000 });
      } catch {
        // It can answer "User canceled" and still quit; the wait below decides.
      }
      for (let i = 0; i < 40; i++) {
        if (!running()) return;
        await new Promise((resolve) => setTimeout(resolve, 500));
      }
      throw new Error("Stream Deck did not quit within 20 s; nothing was written");
    },
    launch: () => execFileSync("/usr/bin/open", ["-a", "Elgato Stream Deck"]),
  };
}

function printPlans(plans) {
  for (const plan of plans) {
    console.log(`${plan.name} (${plan.id})`);
    for (const change of plan.changes) console.log(`  ${change}`);
  }
}

async function main(argv) {
  const home = os.homedir();
  let parsed;
  try {
    parsed = parseArgs({
      args: argv,
      allowPositionals: true,
      options: {
        file: { type: "string", default: path.join(home, ".config/ops/decks.json") },
        profiles: { type: "string", default: path.join(home, "Library/Application Support/com.elgato.StreamDeck/ProfilesV3") },
        backups: { type: "string", default: path.join(home, ".local/state/ops/deck-backups") },
        force: { type: "boolean", default: false },
      },
    });
  } catch (e) {
    console.error(`deck-layout: ${e.message}`);
    return 2;
  }
  const { values, positionals } = parsed;
  const command = positionals[0];
  if (positionals.length !== 1 || !["export", "diff", "apply"].includes(command)) {
    console.error("usage: deck-layout.mjs export|diff|apply [--file PATH] [--profiles DIR] [--backups DIR] [--force]");
    return 2;
  }
  try {
    if (command === "export") {
      if (fs.existsSync(values.file) && !values.force) throw new Error(`${values.file} exists; pass --force to replace it with the current pages`);
      const layout = exportLayout(values.profiles);
      if (layout.pages.length === 0) throw new Error("no page named LCARS found; create one in the Stream Deck app first");
      fs.mkdirSync(path.dirname(values.file), { recursive: true });
      writeAtomically(values.file, `${JSON.stringify(layout, null, 2)}\n`);
      console.log(`wrote ${layout.pages.length} page(s) to ${values.file}`);
      return 0;
    }
    const layout = readJson(values.file);
    const actions = loadActions(fileURLToPath(new URL("../packages/plugin/io.gamov.lcars.sdPlugin/manifest.json", import.meta.url)));
    if (command === "diff") {
      const plans = planLayout(layout, values.profiles, actions);
      printPlans(plans);
      if (plans.length === 0) console.log("the decks match the file");
      return 0;
    }
    const { plans, backup } = await applyLayout({ layout, profiles: values.profiles, actions, backups: values.backups, app: streamDeckApp() });
    printPlans(plans);
    console.log(plans.length === 0 ? "the decks match the file; nothing written" : `applied; the old pages are in ${backup}`);
    return 0;
  } catch (e) {
    const hint = e.code === "ENOENT" && e.path === values.file ? " (run `make deck-export` first)" : "";
    console.error(`deck-layout: ${e.message}${hint}`);
    return 1;
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv.slice(2));
}
