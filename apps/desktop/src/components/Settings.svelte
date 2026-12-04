<!-- Settings: un panel encima de todo, con secciones que se abren y cierran (como en
     Ethereon). Cada cambio se guarda al momento; la key de Deepgram se prueba antes. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getVersion } from "@tauri-apps/api/app";
  import { AppWindow, AudioLines, Bot, Captions, Check, Copy, Download, Keyboard, Power, RefreshCw, X } from "@lucide/svelte";
  import Section from "./Section.svelte";
  import Switch from "./Switch.svelte";
  import Seg from "./Seg.svelte";
  import { api, errText, type AppAudio, type McpInfo, type ModelInfo, type Settings } from "../lib/api";
  import { run, saveSettings, ui } from "../lib/state.svelte";

  let apps = $state<AppAudio[]>([]);
  let models = $state<ModelInfo[]>([]);
  let progress = $state<Record<string, number | string>>({});
  let mcp = $state<McpInfo | null>(null);
  let key = $state("");
  let keyMsg = $state("");
  let keyErr = $state(false);
  let keyBusy = $state(false);
  let exe = $state("");
  let version = $state("");
  let copied = $state("");
  // Boton de actualizar: "checking" mientras pregunta; "latest" un rato si ya esta al dia.
  let upd = $state<"" | "checking" | "latest">("");
  let updErr = $state("");

  async function checkUpdate() {
    if (ui.update?.status === "ready") return run(() => api.updateNow());
    upd = "checking";
    updErr = "";
    try {
      const r = await api.updateCheck();
      upd = r ? "" : "latest";
      if (!r) setTimeout(() => (upd = ""), 3000);
    } catch (e) {
      upd = "";
      updErr = errText(e);
    }
  }

  type Opt<K extends keyof Settings> = { value: Settings[K]; label: string }[];
  const TRIGGERS: Opt<"trigger"> = [
    { value: "auto", label: "Automatically" },
    { value: "manual", label: "Only when I ask" },
  ];
  const ENGINES: Opt<"engine"> = [
    { value: "deepgram", label: "Deepgram" },
    { value: "whisper", label: "Whisper" },
  ];
  const LANGUAGES: Opt<"language"> = [
    { value: "multi", label: "Spanish + English" },
    { value: "es", label: "Spanish" },
    { value: "en", label: "English" },
  ];

  /** "ctrl+shift+space" → "Ctrl+Shift+Space". */
  const pretty = (k: string) => k.split("+").map((p) => p[0].toUpperCase() + p.slice(1)).join("+");

  const s = $derived(ui.settings!);
  const sourceExe = $derived(s.source.kind === "process" ? s.source.exe : "");

  async function loadApps() {
    apps = await api.apps();
  }

  onMount(() => {
    loadApps();
    api.models().then((m) => (models = m));
    api.mcpInfo().then((m) => (mcp = m));
    getVersion().then((v) => (version = v));
    const un = listen<{ name: string; pct?: number; done?: boolean; error?: string }>("model", async (e) => {
      const p = e.payload;
      progress[p.name] = p.error ? `Error: ${p.error}` : (p.pct ?? 0);
      if (p.done) {
        delete progress[p.name];
        models = await api.models();
      }
    });
    return () => un.then((f) => f());
  });

  async function saveKey(value: string) {
    keyBusy = true;
    keyErr = false;
    keyMsg = "Checking with Deepgram…";
    try {
      ui.hasKey = await api.deepgramKeySet(value);
      keyMsg = ui.hasKey ? "Saved, encrypted for this Windows user." : "Removed.";
      key = "";
    } catch (e) {
      keyErr = true;
      keyMsg = errText(e);
    } finally {
      keyBusy = false;
    }
  }

  async function copy(id: string, text: string) {
    await api.copy(text);
    copied = id;
    setTimeout(() => copied === id && (copied = ""), 1500);
  }

  function useExe() {
    const v = exe.trim().toLowerCase();
    if (!v) return;
    saveSettings({ source: { kind: "process", exe: v.endsWith(".exe") ? v : `${v}.exe` } });
    exe = "";
  }

  const sourceSummary = $derived(sourceExe || "Whole system");
  const engineSummary = $derived(s.engine === "whisper" ? `Whisper ${s.whisper_model}, on this PC` : `Deepgram${ui.hasKey ? "" : ", key missing"}`);
</script>

<div class="settings" role="dialog" aria-label="Settings">
  <header class="top" data-tauri-drag-region>
    <h2 data-tauri-drag-region>Settings</h2>
    <span class="grow" data-tauri-drag-region></span>
    <button class="icon-btn" onclick={() => (ui.settings_open = false)} title="Close (Esc)" aria-label="Close settings"><X size={16} /></button>
  </header>

  <div class="scroll">
    <Section id="audio" title="Audio" summary={`${sourceSummary}${s.mic ? " + your mic" : ""}`} icon={AudioLines}>
      <div class="field">
        Listen to
        <div class="list" role="radiogroup" aria-label="What to listen to">
          <button class="opt" role="radio" aria-checked={s.source.kind === "system"} onclick={() => saveSettings({ source: { kind: "system" } })}>
            <span class="radio"></span>
            <span class="txt"><span>Whole system</span><span class="hint">Everything that plays on this PC</span></span>
          </button>
          {#each apps as a (a.exe)}
            <button class="opt" role="radio" aria-checked={sourceExe === a.exe} onclick={() => saveSettings({ source: { kind: "process", exe: a.exe } })}>
              <span class="radio"></span>
              <span class="txt">
                <span>{a.hint ?? a.exe}</span>
                <span class="hint">{a.exe}{a.active ? " · playing now" : ""}</span>
              </span>
              {#if a.active}<span class="live" title="Playing now"></span>{/if}
            </button>
          {/each}
          {#if sourceExe && !apps.some((a) => a.exe === sourceExe)}
            <button class="opt" role="radio" aria-checked="true">
              <span class="radio"></span>
              <span class="txt"><span>{sourceExe}</span><span class="hint">Not running right now</span></span>
            </button>
          {/if}
        </div>
        <div class="row">
          <input placeholder="Other app, e.g. slack.exe" bind:value={exe} spellcheck="false" aria-label="Other app executable" onkeydown={(e) => e.key === "Enter" && useExe()} />
          <button class="btn" disabled={!exe.trim()} onclick={useExe}>Use</button>
          <button class="icon-btn" onclick={loadApps} title="Refresh the list" aria-label="Refresh the list"><RefreshCw size={14} /></button>
        </div>
        <span class="hint">One app keeps notifications and music out. A browser is captured with all its tabs.</span>
      </div>

      <Switch checked={s.mic} onchange={(v) => saveSettings({ mic: v })}>
        <span class="txt"><span>Transcribe my microphone too</span><span class="hint">Claude gets both sides of the conversation</span></span>
      </Switch>

      <div class="field">
        Send questions to Claude
        <Seg value={s.trigger} options={TRIGGERS} onchange={(v) => saveSettings({ trigger: v })} />
        <span class="hint">{s.trigger === "auto" ? "Every question someone asks in the meeting." : "With Ask, or Ctrl+Shift+Enter from anywhere."}</span>
      </div>
    </Section>

    <Section id="engine" title="Transcription" summary={engineSummary} icon={Captions}>
      <div class="field">
        Engine
        <Seg value={s.engine} options={ENGINES} onchange={(v) => saveSettings({ engine: v })} />
        <span class="hint">{s.engine === "deepgram" ? "Cloud, live text while they speak, ~300 ms." : "On this PC, nothing leaves it, ~0.3 s per sentence with base."}</span>
      </div>

      <div class="field">
        Language
        <Seg value={s.language} options={LANGUAGES} onchange={(v) => saveSettings({ language: v })} />
      </div>

      {#if s.engine === "deepgram"}
        <div class="field">
          <span class="row">Deepgram API key <span class="chip" class:ok={ui.hasKey} class:warn={!ui.hasKey}>{ui.hasKey ? "Saved" : "Missing"}</span></span>
          <div class="row">
            <input type="password" placeholder={ui.hasKey ? "Saved. Paste a new one to replace it." : "Paste your key"} bind:value={key} spellcheck="false" aria-label="Deepgram API key" onkeydown={(e) => e.key === "Enter" && key.trim() && saveKey(key)} />
            <button class="btn primary" disabled={keyBusy || !key.trim()} onclick={() => saveKey(key)}>Save</button>
            {#if ui.hasKey}<button class="btn danger" disabled={keyBusy} onclick={() => saveKey("")}>Remove</button>{/if}
          </div>
          {#if keyMsg}<span class="hint" class:bad={keyErr}>{keyMsg}</span>{/if}
          <span class="hint">Free credit at console.deepgram.com. Stored encrypted with Windows (DPAPI).</span>
        </div>
      {:else}
        <div class="field">
          Whisper model
          <div class="list" role="radiogroup" aria-label="Whisper model">
            {#each models as m (m.name)}
              <div class="opt model" class:off={!m.downloaded}>
                <button class="pick" role="radio" aria-checked={s.whisper_model === m.name} disabled={!m.downloaded} onclick={() => saveSettings({ whisper_model: m.name })}>
                  <span class="radio"></span>
                  <span class="txt"><span>{m.name}</span><span class="hint">{m.mb} MB · {m.note}</span></span>
                </button>
                {#if !m.downloaded}
                  {#if progress[m.name] !== undefined}
                    <span class="chip" class:bad={typeof progress[m.name] === "string"}>{typeof progress[m.name] === "number" ? `${progress[m.name]}%` : progress[m.name]}</span>
                  {:else}
                    <button class="btn sm" onclick={() => { progress[m.name] = 0; api.modelDownload(m.name); }}><Download size={12} /> Download</button>
                  {/if}
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </Section>

    <Section id="claude" title="Claude Code" summary={ui.status.mcp === "ok" ? `MCP ready on port ${s.port}` : `MCP: ${ui.status.mcp}`} icon={Bot}>
      {#if mcp}
        <div class="field">
          Fastest: questions are pushed to Claude
          <span class="hint">1. Add Umbra to Claude Code once:</span>
          <div class="cmd"><code>{mcp.channel_add}</code><button class="icon-btn" onclick={() => copy("add", mcp!.channel_add)} title="Copy" aria-label="Copy">{#if copied === "add"}<Check size={14} />{:else}<Copy size={14} />{/if}</button></div>
          <span class="hint">2. Start Claude with the channel on:</span>
          <div class="cmd"><code>{mcp.channel_run}</code><button class="icon-btn" onclick={() => copy("run", mcp!.channel_run)} title="Copy" aria-label="Copy">{#if copied === "run"}<Check size={14} />{:else}<Copy size={14} />{/if}</button></div>
        </div>
        <div class="field">
          Or: plain MCP, Claude waits for questions in a loop
          <div class="cmd"><code>{mcp.http_add}</code><button class="icon-btn" onclick={() => copy("http", mcp!.http_add)} title="Copy" aria-label="Copy">{#if copied === "http"}<Check size={14} />{:else}<Copy size={14} />{/if}</button></div>
          <span class="hint">Then tell Claude: "{mcp.http_prompt}"</span>
        </div>
      {/if}
    </Section>

    <Section id="window" title="Window" summary={s.hide_from_capture ? "Hidden from screen sharing" : "Visible in screen sharing"} icon={AppWindow}>
      <Switch checked={s.hide_from_capture} onchange={(v) => saveSettings({ hide_from_capture: v })}>
        <span class="txt"><span>Hide from screen sharing and recordings</span><span class="hint">Meet, Teams, Zoom and OBS see through it</span></span>
      </Switch>
      <Switch checked={ui.clickThrough} onchange={(v) => run(() => api.clickThrough(v))}>
        <span class="txt"><span>Click-through</span><span class="hint">Clicks go to the window behind. Ctrl+Shift+X turns it off.</span></span>
      </Switch>
      <Switch checked={s.tray} onchange={(v) => saveSettings({ tray: v })}>
        <span class="txt"><span>Tray icon</span><span class="hint">Off: only the hotkeys open Umbra</span></span>
      </Switch>
      <div class="field">
        <span class="row">Background opacity <span class="grow"></span><span class="faint">{s.opacity}%</span></span>
        <input type="range" min="30" max="100" step="1" value={s.opacity} oninput={(e) => saveSettings({ opacity: Number(e.currentTarget.value) })} aria-label="Background opacity" />
      </div>
    </Section>

    <Section id="keys" title="Shortcuts" summary="Work from any app" icon={Keyboard}>
      <div class="keys">
        {#each ui.hotkeys as h (h.keys)}
          <span class="kbd" class:busy={ui.busyHotkeys.includes(h.keys)}>{pretty(h.keys)}</span>
          <span class="muted">{h.action}{ui.busyHotkeys.includes(h.keys) ? " (taken by another app)" : ""}</span>
        {/each}
      </div>
    </Section>

    <div class="bottom">
      <button
        class="btn"
        onclick={checkUpdate}
        disabled={upd === "checking" || ui.update?.status === "downloading"}
        title={ui.update?.status === "ready" ? "Installs now and restarts Umbra" : "Look for a new version now"}
      >
        {#if ui.update?.status === "ready"}
          <Download size={13} /> Install {ui.update.version}
        {:else if ui.update?.status === "downloading"}
          <RefreshCw size={13} class="spin" /> Downloading {ui.update.version}
        {:else if upd === "checking"}
          <RefreshCw size={13} class="spin" /> Checking
        {:else if upd === "latest"}
          <Check size={13} /> Up to date
        {:else}
          <RefreshCw size={13} /> Check for updates
        {/if}
      </button>
      <span class="faint ellipsis" class:bad={updErr} title={updErr}>{updErr || `Umbra ${version}`}</span>
      <button class="btn danger" onclick={() => (ui.confirmQuit = true)}><Power size={13} /> Quit</button>
    </div>
  </div>
</div>

<style>
  .settings {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    background: var(--bg-solid);
    animation: rise 0.22s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  .top {
    display: flex;
    align-items: center;
    height: 42px;
    padding: 0 6px 0 14px;
    flex: none;
  }
  h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 2px 8px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overscroll-behavior: contain;
  }
  /* Que las secciones abiertas empujen hacia abajo en vez de achicarse. */
  .scroll > :global(*) {
    flex: none;
  }
  .txt {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    text-align: left;
    color: var(--text);
    font-weight: 450;
    font-size: 13px;
  }
  .list {
    display: flex;
    flex-direction: column;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
    overflow: hidden;
    max-height: 210px;
    overflow-y: auto;
  }
  .opt,
  .pick {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 7px 10px;
    text-align: left;
  }
  .opt + .opt {
    border-top: var(--border) solid var(--line);
  }
  .opt.model {
    padding: 0 10px 0 0;
  }
  .opt.model .pick {
    flex: 1;
  }
  .pick:disabled {
    cursor: default;
  }
  .off .txt > span:first-child {
    color: var(--text-2);
  }
  @media (hover: hover) and (pointer: fine) {
    button.opt:hover,
    .pick:not(:disabled):hover {
      background: var(--hover);
    }
  }
  .radio {
    width: 14px;
    height: 14px;
    flex: none;
    border-radius: 50%;
    border: var(--border) solid var(--line-strong);
    transition: border-width 0.15s, border-color 0.15s;
  }
  [aria-checked="true"] > .radio {
    border: 4px solid var(--accent);
  }
  .live {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
    flex: none;
    margin-left: auto;
  }
  .cmd {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: start;
    gap: 4px;
    padding: 6px 4px 6px 10px;
    background: var(--bg-solid);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
  }
  .cmd code {
    color: var(--text);
    font-size: 11.5px;
    font-weight: 400;
    word-break: break-all;
    user-select: text;
    padding-top: 5px;
  }
  .hint.bad {
    color: var(--danger);
  }
  .keys {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 12px;
    align-items: center;
    font-size: 12px;
  }
  .kbd {
    padding: 1px 6px;
    border: var(--border) solid var(--line-strong);
    border-bottom-width: 2px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    font-size: 11.5px;
  }
  .kbd.busy {
    color: var(--danger);
  }
  .bottom {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 6px 0;
    font-size: 11.5px;
  }
  .bottom .faint {
    flex: 1;
    min-width: 0;
    text-align: center;
  }
  .bottom .faint.bad {
    color: var(--danger);
  }
</style>
