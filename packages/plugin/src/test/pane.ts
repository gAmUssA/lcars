import type { Pane } from "../ops/types";

export function pane(id: string, overrides: Partial<Pane> = {}): Pane {
  const [session, pane_id] = id.split("/");
  return {
    id, session, workspace_id: "w1", tab_id: "w1:t1", pane_id,
    agent: "claude", name: null, state: "idle", title: null, cwd: null, model: null,
    summary: null, pending_prompt: null, focused: false, seq: 0, updated_at_ms: 0,
    ...overrides,
  };
}
