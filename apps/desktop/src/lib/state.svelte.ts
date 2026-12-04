// Estado de la interfaz: se llena con `snapshot` al arrancar y despues solo con eventos
// del backend. Las vistas leen de aca y no llaman a Tauri directamente salvo con `api`.
import { listen as on } from "@tauri-apps/api/event";
import { api, errText, type Answer, type Ask, type Line, type Settings, type Snapshot, type Speaker, type Status, type UpdateInfo } from "./api";

/** Frases que se dibujan (las viejas siguen en el backend y en el MCP). */
const KEEP_LINES = 400;

export type Mode = "NORMAL" | "INSERT" | "COMMAND";

export const ui = $state({
  ready: false,
  lines: [] as Line[],
  partial: { them: "", me: "" } as Record<Speaker, string>,
  answer: { ask_id: null, text: "", done: true, latency_ms: null } as Answer,
  lastAsk: null as Ask | null,
  settings: null as Settings | null,
  hasKey: false,
  status: { listening: false, them: "", me: "off", mcp: "starting" } as Status,
  level: { them: 0, me: 0 } as Record<Speaker, number>,
  clickThrough: false,
  hotkeys: [] as Snapshot["hotkeys"],
  busyHotkeys: [] as string[],
  mode: "NORMAL" as Mode,
  /** Lo que se muestra en la linea de comandos cuando no se esta escribiendo. */
  message: "" as string,
  messageKind: "info" as "info" | "error",
  float: null as null | "settings" | "help",
  /** Cuando se mando la ultima pregunta (para mostrar "waiting for Claude"). */
  askedAt: 0,
  update: null as UpdateInfo | null,
});

export function say(text: string, kind: "info" | "error" = "info") {
  ui.message = text;
  ui.messageKind = kind;
}

export function applyOpacity(pct: number) {
  document.documentElement.style.setProperty("--alpha", String(Math.min(100, Math.max(30, pct)) / 100));
}

export async function init() {
  const s = await api.snapshot();
  ui.lines = s.lines;
  ui.partial = { them: s.partial_them, me: s.partial_me };
  ui.answer = s.answer;
  ui.lastAsk = s.last_ask;
  ui.settings = s.settings;
  ui.hasKey = s.has_key;
  ui.status = s.status;
  ui.clickThrough = s.click_through;
  ui.hotkeys = s.hotkeys;
  ui.busyHotkeys = s.busy_hotkeys;
  ui.update = s.update;
  applyOpacity(s.settings.opacity);
  if (s.busy_hotkeys.length) say(`E: hotkeys taken by another app: ${s.busy_hotkeys.join(", ")}`, "error");
  ui.ready = true;

  await on<Line>("line", (e) => {
    ui.lines.push(e.payload);
    if (ui.lines.length > KEEP_LINES) ui.lines.splice(0, ui.lines.length - KEEP_LINES);
  });
  await on<{ who: Speaker; text: string }>("partial", (e) => (ui.partial[e.payload.who] = e.payload.text));
  await on<Answer>("answer", (e) => {
    ui.answer = e.payload;
    ui.askedAt = 0;
  });
  await on<Ask>("ask", (e) => {
    ui.lastAsk = e.payload;
    ui.askedAt = Date.now();
  });
  await on<Status>("status", (e) => (ui.status = e.payload));
  await on<{ who: Speaker; rms: number }>("level", (e) => (ui.level[e.payload.who] = e.payload.rms));
  await on<UpdateInfo | null>("update", (e) => (ui.update = e.payload));
  await on<boolean>("click_through", (e) => (ui.clickThrough = e.payload));
  await on<string>("error", (e) => say(`E: ${e.payload}`, "error"));
  await on("cleared", () => {
    ui.lines = [];
    ui.answer = { ask_id: null, text: "", done: true, latency_ms: null };
  });
}

/** Corre una accion del backend y muestra el error en la linea de comandos. */
export async function run(f: () => Promise<unknown>, ok?: string) {
  try {
    await f();
    if (ok) say(ok);
  } catch (e) {
    say(`E: ${errText(e)}`, "error");
  }
}

export async function toggleListen() {
  await run(() => api.listen(!ui.status.listening));
}

export async function saveSettings(patch: Partial<Settings>) {
  if (!ui.settings) return;
  const next = { ...ui.settings, ...patch };
  try {
    ui.settings = await api.settingsSet(next);
    applyOpacity(ui.settings.opacity);
  } catch (e) {
    say(`E: ${errText(e)}`, "error");
  }
}
