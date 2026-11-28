// Key images as inline SVG data URIs. Adapted from
// timvdhoorn/stream-deck-herdr-plugin (MIT, see THIRD_PARTY_NOTICES.md):
// status colour + glyph, agent badge, wrapped label. LCARS adds the session tag
// and the dimmed "Ops offline" treatment; the pin marker is gone.
import { presentation, type AgentStatus } from "./status";
import { AGENT_ICON } from "./agent-icons";

export type KeyView = {
  label: string;
  status: AgentStatus;
  agent: string;
  /** Short session tag for a multi-session fleet, or null. */
  session: string | null;
  /** False when Ops is unreachable: the key keeps its last state but dims. */
  live: boolean;
};

function toDataUri(svg: string): string {
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

export function escapeXml(value: string): string {
  const map: Record<string, string> = { "<": "&lt;", ">": "&gt;", "&": "&amp;", "'": "&apos;", '"': "&quot;" };
  return value.replace(/[<>&'"]/g, (c) => map[c] ?? c);
}

// Wrap a label into up to maxLines lines of at most perLine chars, breaking
// at spaces when a word fits and inside a word only when it is longer than a
// line. The last line is ellipsised if text remains.
export function wrapLabel(label: string, perLine: number, maxLines: number): string[] {
  const words = label.trim().split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  let current = "";
  let overflow = false;
  const flush = (): boolean => {
    if (lines.length === maxLines) return false;
    lines.push(current);
    current = "";
    return true;
  };
  for (let i = 0; i < words.length && !overflow; i++) {
    let word = words[i];
    if (current && current.length + 1 + word.length <= perLine) {
      current = `${current} ${word}`;
      continue;
    }
    if (current && !flush()) {
      overflow = true;
      break;
    }
    while (word.length > perLine) {
      current = word.slice(0, perLine);
      word = word.slice(perLine);
      if (lines.length === maxLines - 1) {
        overflow = true;
        break;
      }
      flush();
    }
    if (overflow) {
      current = `${current.slice(0, perLine - 1)}…`;
      lines.push(current);
      return lines;
    }
    current = word;
    if (i === words.length - 1) flush();
    else if (lines.length === maxLines) overflow = true;
  }
  if (overflow || (current && lines.length === maxLines)) {
    const last = lines.length === maxLines ? lines.pop()! : current;
    const cut = last.length >= perLine ? last.slice(0, perLine - 1) : last;
    lines.push(`${cut}…`);
    return lines;
  }
  if (current) lines.push(current);
  return lines.length ? lines : [""];
}

// Short 2-letter code per known herdr agent integration; falls back to the
// first two letters of any other agent name.
const AGENT_CODE: Record<string, string> = {
  claude: "CL", codex: "CX", copilot: "CP", cursor: "CU", devin: "DV", droid: "DR", grok: "GK",
  kimi: "KM", opencode: "OC", kilo: "KL", hermes: "HM", qodercli: "QC", pi: "PI", omp: "OM",
  qwen: "QW", letta: "LT", mastracode: "MC", "antigravity-cli": "AG",
};

function agentCode(name: string): string {
  return AGENT_CODE[name.toLowerCase()] ?? name.slice(0, 2).toUpperCase();
}

// Agent-type logo, centred in the upper half of the key: a monochrome logo
// when one exists, otherwise the 2-letter code. The title sits beneath it.
export const BADGE_SIZE = 46;
const BADGE_Y = 10;

function agentBadge(name: string): string {
  const icon = AGENT_ICON[name.toLowerCase()];
  const x = (144 - BADGE_SIZE) / 2;
  if (icon) {
    const [minX, minY, w, h] = icon.vb.split(/\s+/).map(Number);
    const scale = BADGE_SIZE / Math.max(w, h);
    const transform = `translate(${x} ${BADGE_Y}) scale(${scale}) translate(${-minX} ${-minY})`;
    return `<g transform="${transform}" fill="#ffffff" fill-opacity="0.95" fill-rule="evenodd">${icon.body}</g>`;
  }
  return (
    `<text x="72" y="${BADGE_Y + 36}" font-family="sans-serif" font-size="34" font-weight="bold" ` +
    `fill="#ffffff" fill-opacity="0.9" text-anchor="middle">${escapeXml(agentCode(name))}</text>`
  );
}

export function renderEmptySvg(): string {
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144"><rect width="144" height="144" rx="16" fill="#000"/></svg>`,
  );
}

/** Shown on every key while Ops has never connected. */
export function renderOfflineSvg(): string {
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144">` +
      `<rect width="144" height="144" rx="16" fill="#0a0a0a"/>` +
      `<text x="72" y="66" font-family="sans-serif" font-size="26" fill="#444" text-anchor="middle">OPS</text>` +
      `<text x="72" y="96" font-family="sans-serif" font-size="18" fill="#444" text-anchor="middle">offline</text>` +
      `</svg>`,
  );
}

/** Label typography: three lines of up to 11 characters at 19 px, natural width. */
export const LABEL_CHARS_PER_LINE = 11;
export const LABEL_LINES = 3;
export const LABEL_FONT_PX = 19;
const LABEL_LINE_HEIGHT = 22;
/** First title baseline, just under the logo; lines hang from here. */
const LABEL_FIRST_BASELINE = 84;

export type WorkspaceView = {
  label: string;
  state: AgentStatus;
  agents: number;
  session: string | null;
  focused: boolean;
  /** The agent keys are narrowed to this workspace. */
  filtered?: boolean;
  live: boolean;
};

/** LCARS orange: marks the key whose filter is narrowing the agent keys. */
export const FILTER_COLOR = "#FF9C00";

function filterRing(on: boolean | undefined): string {
  return on ? `<rect x="4" y="4" width="136" height="136" rx="14" fill="none" stroke="${FILTER_COLOR}" stroke-width="8"/>` : "";
}

/** Workspace key: state colour, name, agent count, focus ring, filter ring. */
export function renderWorkspaceKey(view: WorkspaceView | null): string {
  if (!view) return renderEmptySvg();
  const { color } = presentation(view.state);
  const lines = wrapLabel(view.label, LABEL_CHARS_PER_LINE, 2);
  const labelSvg = lines
    .map((line, i) => `<text x="72" y="${64 + i * 22}" font-family="sans-serif" font-size="${LABEL_FONT_PX}" font-weight="bold" fill="#fff" text-anchor="middle">${escapeXml(line)}</text>`)
    .join("");
  const agents = view.agents === 1 ? "1 agent" : `${view.agents} agents`;
  const session = view.session ? `<text x="136" y="24" font-family="sans-serif" font-size="14" font-weight="bold" fill="#ffffff" fill-opacity="0.8" text-anchor="end">${escapeXml(view.session)}</text>` : "";
  const ring = view.focused ? `<rect x="4" y="4" width="136" height="136" rx="14" fill="none" stroke="#fff" stroke-width="4"/>` : "";
  const dim = view.live ? "" : `<rect width="144" height="144" rx="16" fill="#000" fill-opacity="0.6"/>`;
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144">` +
      `<rect width="144" height="144" rx="16" fill="${color}"/>` +
      `<text x="10" y="26" font-family="sans-serif" font-size="14" fill="#fff" fill-opacity="0.8" text-anchor="start">WS</text>` +
      session +
      labelSvg +
      `<text x="72" y="122" font-family="sans-serif" font-size="16" fill="#fff" fill-opacity="0.85" text-anchor="middle">${escapeXml(agents)}</text>` +
      filterRing(view.filtered) +
      ring +
      dim +
      `</svg>`,
  );
}

export type SessionView = {
  /** Herdr session name as Ops lists it. */
  name: string;
  /** Machine tag for a remote session, or null on the deck's own machine. */
  machine: string | null;
  /** `rex` tags a local session REX instead of LOCAL. */
  source?: "herdr" | "rex";
  /** Worst agent state in the session; null when it has no agents. */
  worst: AgentStatus | null;
  agents: number;
  blocked: number;
  connected: boolean;
  /** The agent keys are filtered to this session. */
  selected: boolean;
  /** "2/3" while the deck's wall has more than one page, else null. */
  page: string | null;
  live: boolean;
};

/** Session key: one Herdr session, coloured by its worst agent, filter ring when selected. */
export function renderSessionKey(view: SessionView | null): string {
  if (!view) return renderEmptySvg();
  const color = view.connected && view.worst ? presentation(view.worst).color : "#3a3a3a";
  const lines = wrapLabel(view.name, LABEL_CHARS_PER_LINE, 2);
  const labelSvg = lines
    .map((line, i) => `<text x="72" y="${64 + i * 22}" font-family="sans-serif" font-size="${LABEL_FONT_PX}" font-weight="bold" fill="#fff" text-anchor="middle">${escapeXml(line)}</text>`)
    .join("");
  const status = !view.connected
    ? "offline"
    : view.blocked > 0
      ? `${view.blocked} blocked`
      : view.agents === 1
        ? "1 agent"
        : `${view.agents} agents`;
  const corner = (x: number, anchor: string, text: string | null): string =>
    text ? `<text x="${x}" y="24" font-family="sans-serif" font-size="14" font-weight="bold" fill="#fff" fill-opacity="0.8" text-anchor="${anchor}">${escapeXml(text)}</text>` : "";
  const dim = view.live && view.connected ? "" : `<rect width="144" height="144" rx="16" fill="#000" fill-opacity="0.6"/>`;
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144">` +
      `<rect width="144" height="144" rx="16" fill="${color}"/>` +
      corner(10, "start", view.machine ? view.machine.slice(0, 6).toUpperCase() : view.source === "rex" ? "REX" : "LOCAL") +
      corner(136, "end", view.page) +
      labelSvg +
      `<text x="72" y="122" font-family="sans-serif" font-size="16" fill="#fff" fill-opacity="0.85" text-anchor="middle">${escapeXml(status)}</text>` +
      filterRing(view.selected) +
      dim +
      `</svg>`,
  );
}

/** A plain utility key: big title, small subtitle, flat colour. */
export function renderLabelKey(view: { title: string; subtitle: string; color: string }): string {
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144">` +
      `<rect width="144" height="144" rx="16" fill="${view.color}"/>` +
      `<text x="72" y="70" font-family="sans-serif" font-size="28" font-weight="bold" fill="#fff" text-anchor="middle">${escapeXml(view.title)}</text>` +
      `<text x="72" y="104" font-family="sans-serif" font-size="17" fill="#fff" fill-opacity="0.85" text-anchor="middle">${escapeXml(view.subtitle)}</text>` +
      `</svg>`,
  );
}

export function renderKeySvg(view: KeyView | null): string {
  if (!view) return renderEmptySvg();
  const { color, glyph } = presentation(view.status);
  const lines = wrapLabel(view.label, LABEL_CHARS_PER_LINE, LABEL_LINES);
  const firstY = LABEL_FIRST_BASELINE;
  const labelSvg = lines
    .map((line, i) => {
      const y = firstY + i * LABEL_LINE_HEIGHT;
      return `<text x="72" y="${y}" font-family="sans-serif" font-size="${LABEL_FONT_PX}" fill="#fff" text-anchor="middle">${escapeXml(line)}</text>`;
    })
    .join("");
  const session = view.session
    ? `<text x="136" y="24" font-family="sans-serif" font-size="14" font-weight="bold" fill="#ffffff" fill-opacity="0.8" text-anchor="end">${escapeXml(view.session)}</text>`
    : "";
  // Dim the whole key when Ops is gone so stale state reads as stale.
  const dim = view.live ? "" : `<rect width="144" height="144" rx="16" fill="#000" fill-opacity="0.6"/>`;
  return toDataUri(
    `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144">` +
      `<rect width="144" height="144" rx="16" fill="${color}"/>` +
      `<text x="10" y="26" font-family="sans-serif" font-size="20" fill="#fff" text-anchor="start">${glyph}</text>` +
      agentBadge(view.agent) +
      session +
      labelSvg +
      dim +
      `</svg>`,
  );
}
