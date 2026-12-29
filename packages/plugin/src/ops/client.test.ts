import { expect, onTestFinished, test, vi } from "vitest";
import { EventEmitter, once } from "node:events";
import { WebSocketServer, type WebSocket } from "ws";
import { createOpsClient, wsUrl, type OpsClientOptions } from "./client";
import type { FleetView } from "./types";

const view = (n: number): FleetView => ({
  workspaces: [],
  sessions: [{ name: "h", source: "herdr" as const, machine: "h", local: false, connected: true, version: "0.9.4", protocol: 22, error: null, updated_at_ms: n }],
  panes: [],
});

async function connect(options: Pick<OpsClientOptions, "token" | "onLog"> = {}) {
  const server = new WebSocketServer({ host: "127.0.0.1", port: 0, path: "/fleet/ws" });
  await once(server, "listening");
  const { port } = server.address() as { port: number };
  const events = new EventEmitter();
  const views: FleetView[] = [];
  const downs: string[] = [];
  const client = createOpsClient({
    url: `http://127.0.0.1:${port}`,
    ...options,
    onView(v) { views.push(v); events.emit("view"); },
    onDown(reason) { downs.push(reason); events.emit("down"); },
  });
  onTestFinished(async () => {
    client.stop();
    vi.useRealTimers();
    for (const ws of server.clients) ws.terminate();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  });
  const connected = once(server, "connection");
  client.start();
  const [first] = await connected;
  async function send(ws: WebSocket, n: number) {
    const received = once(events, "view");
    ws.send(JSON.stringify({ api: 2, ...view(n) }));
    await received;
  }
  // A received view proves the client completed its side of the handshake.
  await send(first, 1);
  return { server, client, first, send, events, views, downs };
}

test("wsUrl maps the http base to the /fleet/ws endpoint", () => {
  expect(wsUrl("http://127.0.0.1:7677")).toBe("ws://127.0.0.1:7677/fleet/ws");
  expect(wsUrl("http://127.0.0.1:7677/")).toBe("ws://127.0.0.1:7677/fleet/ws");
  expect(wsUrl("https://ops.example:8443/base")).toBe("wss://ops.example:8443/base/fleet/ws");
});

test("delivers parsed views and ignores malformed messages", async () => {
  const logs: string[] = [];
  const { first, send, views } = await connect({ onLog: (message) => logs.push(message) });
  first.send("{not json");
  await send(first, 2);
  expect(views.map((v) => v.sessions[0].updated_at_ms)).toEqual([1, 2]);
  expect(logs.some((l) => l.includes("malformed"))).toBe(true);
});

test("reports a loss once and reconnects after one second", async () => {
  const token = vi.fn(() => null);
  const { server, first, send, events, views, downs } = await connect({ token });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const lost = once(events, "down");
  first.close(1001, "restart");
  await lost;
  const reconnected = once(server, "connection");
  vi.advanceTimersByTime(999);
  const attemptsBeforeDeadline = token.mock.calls.length;
  vi.advanceTimersByTime(1);
  expect(token).toHaveBeenCalledTimes(2);
  const [second] = await reconnected;
  await send(second, 9);
  expect(attemptsBeforeDeadline).toBe(1);
  expect(views.map((v) => v.sessions[0].updated_at_ms)).toEqual([1, 9]);
  expect(downs).toEqual(["closed (1001)"]);
});

test("stop closes the socket without reporting a loss", async () => {
  const { first, client, downs } = await connect();
  const closed = once(first, "close");
  client.stop();
  await closed;
  expect(downs).toEqual([]);
});
