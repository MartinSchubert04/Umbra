// Comandos de la linea `:` (como en Neovim). Cada uno devuelve un mensaje para mostrar.
import { api } from "./api";
import { run, saveSettings, say, toggleListen, ui } from "./state.svelte";

export const HELP: [string, string][] = [
  [":listen  :stop", "start / stop listening"],
  [":ask [text]", "ask Claude now (about what was just said, or your text)"],
  [":clear", "clear transcript and answer"],
  [":source system | <app.exe>", "what to listen to"],
  [":engine deepgram | whisper", "transcription engine"],
  [":set mic | nomic", "also transcribe your microphone"],
  [":set trigger=auto | manual", "auto: every detected question goes to Claude"],
  [":set opacity=30..100", "background opacity"],
  [":set capture | nocapture", "show / hide Umbra in screen sharing"],
  [":settings", "all settings, Deepgram key, Whisper models, Claude setup"],
  [":q  :quit", "hide the window  /  quit Umbra"],
];

export async function execute(raw: string) {
  const line = raw.trim().replace(/^:/, "");
  if (!line) return;
  const [cmd, ...rest] = line.split(/\s+/);
  const arg = rest.join(" ");
  const s = ui.settings;
  switch (cmd) {
    case "listen":
    case "l":
      if (!ui.status.listening) await toggleListen();
      return;
    case "stop":
    case "pause":
      if (ui.status.listening) await toggleListen();
      return;
    case "ask":
    case "a":
      return run(() => api.ask(arg || undefined));
    case "clear":
      return run(() => api.clear());
    case "source":
    case "src":
      if (!arg) return say(`source=${s?.source.kind === "process" ? s.source.exe : "system"}`);
      return saveSettings({ source: arg === "system" ? { kind: "system" } : { kind: "process", exe: arg.toLowerCase() } });
    case "engine":
      if (arg !== "deepgram" && arg !== "whisper") return say("E: :engine deepgram | whisper", "error");
      return saveSettings({ engine: arg });
    case "set":
    case "se":
      return set(arg);
    case "settings":
    case "options":
      ui.float = "settings";
      return;
    case "help":
    case "h":
      ui.float = "help";
      return;
    case "q":
    case "hide":
      return run(() => api.hide());
    case "qa":
    case "quit":
    case "q!":
      return run(() => api.quit());
    default:
      say(`E492: Not an editor command: ${line}`, "error");
  }
}

async function set(arg: string) {
  const [k, v] = arg.split("=");
  switch (k) {
    case "mic":
      return saveSettings({ mic: true });
    case "nomic":
      return saveSettings({ mic: false });
    case "capture":
      return saveSettings({ hide_from_capture: false });
    case "nocapture":
      return saveSettings({ hide_from_capture: true });
    case "trigger":
      if (v !== "auto" && v !== "manual") return say("E: trigger=auto | manual", "error");
      return saveSettings({ trigger: v });
    case "opacity": {
      const n = Number(v);
      if (!Number.isFinite(n)) return say("E: opacity=30..100", "error");
      return saveSettings({ opacity: Math.round(n) });
    }
    default:
      say(`E518: Unknown option: ${k}`, "error");
  }
}
