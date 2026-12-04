// Tipos y llamadas al backend. Los nombres siguen a los structs de Rust (snake_case).
import { invoke } from "@tauri-apps/api/core";

export type Speaker = "them" | "me";
export type Engine = "deepgram" | "whisper";
export type Source = { kind: "system" } | { kind: "process"; exe: string };

export interface Settings {
  engine: Engine;
  language: "multi" | "es" | "en";
  whisper_model: string;
  source: Source;
  mic: boolean;
  trigger: "auto" | "manual";
  hide_from_capture: boolean;
  tray: boolean;
  opacity: number;
  port: number;
  mcp_token: string;
  deepgram_key: null;
  window: unknown;
}

export interface Line {
  id: number;
  speaker: Speaker;
  text: string;
  at_ms: number;
}

export interface Answer {
  ask_id: number | null;
  text: string;
  done: boolean;
  latency_ms: number | null;
}

export interface Ask {
  id: number;
  question: string;
  context: string;
  kind: "auto" | "manual";
}

export interface Status {
  listening: boolean;
  them: string;
  me: string;
  mcp: string;
}

export interface Snapshot {
  lines: Line[];
  partial_them: string;
  partial_me: string;
  answer: Answer;
  last_ask: Ask | null;
  settings: Settings;
  has_key: boolean;
  status: Status;
  click_through: boolean;
  hotkeys: { keys: string; action: string }[];
  busy_hotkeys: string[];
  update: UpdateInfo | null;
}

export interface UpdateInfo {
  version: string;
  status: "downloading" | "ready";
}

export interface AppAudio {
  exe: string;
  hint: string | null;
  active: boolean;
  has_session: boolean;
}

export interface ModelInfo {
  name: string;
  mb: number;
  note: string;
  downloaded: boolean;
}

export interface McpInfo {
  channel_add: string;
  channel_run: string;
  http_add: string;
  http_prompt: string;
}

export const api = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  settingsSet: (settings: Settings) => invoke<Settings>("settings_set", { settings }),
  deepgramKeySet: (key: string) => invoke<boolean>("deepgram_key_set", { key }),
  listen: (on: boolean) => invoke<void>("listen", { on }),
  ask: (question?: string) => invoke<void>("ask", { question: question ?? null }),
  clear: () => invoke<void>("clear"),
  apps: () => invoke<AppAudio[]>("apps"),
  models: () => invoke<ModelInfo[]>("models_list"),
  modelDownload: (name: string) => invoke<void>("model_download", { name }),
  mcpInfo: () => invoke<McpInfo>("mcp_info"),
  updateNow: () => invoke<void>("update_now"),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  copy: (text: string) => invoke<void>("copy", { text }),
  hide: () => invoke<void>("window_hide"),
  clickThrough: (on: boolean) => invoke<void>("click_through", { on }),
  quit: () => invoke<void>("quit"),
};

/** El error de un comando, como texto. */
export function errText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
