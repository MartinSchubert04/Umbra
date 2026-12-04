<!-- Settings en una flotante con pestañas: Audio, Engine, Claude, Overlay. Cada cambio se
     guarda al momento (no hay boton Save, salvo la key que se prueba contra Deepgram). -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Float from "./Float.svelte";
  import Check from "./Check.svelte";
  import { api, errText, type AppAudio, type McpInfo, type ModelInfo } from "../lib/api";
  import { ui, saveSettings, say } from "../lib/state.svelte";

  const TABS = ["audio", "engine", "claude", "overlay"] as const;
  type Tab = (typeof TABS)[number];
  let tab = $state<Tab>("audio");
  let tabEls: HTMLButtonElement[] = $state([]);

  let apps = $state<AppAudio[]>([]);
  let models = $state<ModelInfo[]>([]);
  let progress = $state<Record<string, number | string>>({});
  let mcp = $state<McpInfo | null>(null);
  let key = $state("");
  let keyMsg = $state("");
  let keyBusy = $state(false);
  let exe = $state("");

  const s = $derived(ui.settings!);
  const sourceExe = $derived(s.source.kind === "process" ? s.source.exe : "");

  async function loadApps() {
    apps = await api.apps();
  }

  onMount(() => {
    loadApps();
    api.models().then((m) => (models = m));
    api.mcpInfo().then((m) => (mcp = m));
    const un = listen<{ name: string; pct?: number; done?: boolean; error?: string }>("model", async (e) => {
      const p = e.payload;
      progress[p.name] = p.error ? `error: ${p.error}` : (p.pct ?? 0);
      if (p.done) {
        delete progress[p.name];
        models = await api.models();
      }
    });
    return () => un.then((f) => f());
  });

  // Flechas entre pestañas (rol tablist), con el foco en la nueva.
  async function tabKey(e: KeyboardEvent) {
    const i = TABS.indexOf(tab);
    const n = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!n) return;
    e.preventDefault();
    tab = TABS[(i + n + TABS.length) % TABS.length];
    await tick();
    tabEls[TABS.indexOf(tab)]?.focus();
  }

  async function saveKey() {
    keyBusy = true;
    keyMsg = "checking…";
    try {
      ui.hasKey = await api.deepgramKeySet(key);
      keyMsg = ui.hasKey ? "saved (encrypted for this Windows user)" : "removed";
      key = "";
    } catch (e) {
      keyMsg = `E: ${errText(e)}`;
    } finally {
      keyBusy = false;
    }
  }

  async function copy(text: string) {
    await api.copy(text);
    say("copied to clipboard");
  }
</script>

<Float title="settings">
  <div class="tabs" role="tablist" aria-label="Settings sections" tabindex="-1" onkeydown={tabKey}>
    {#each TABS as t, i (t)}
      <button
        bind:this={tabEls[i]}
        role="tab"
        id={`tab-${t}`}
        aria-selected={tab === t}
        aria-controls={`panel-${t}`}
        tabindex={tab === t ? 0 : -1}
        class:active={tab === t}
        onclick={() => (tab = t)}>{t}</button
      >
    {/each}
  </div>

  <div class="panel" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
    {#if tab === "audio"}
      <h4>listen to <span class="comment">(the other people in the call)</span></h4>
      <Check radio checked={s.source.kind === "system"} label="Whole system" hint="everything that plays on this PC" onchange={() => saveSettings({ source: { kind: "system" } })} />
      {#each apps as a (a.exe)}
        <Check
          radio
          checked={sourceExe === a.exe}
          label={a.exe}
          hint={`${a.hint ?? ""}${a.active ? " · playing now" : ""}`}
          onchange={() => saveSettings({ source: { kind: "process", exe: a.exe } })}
        />
      {/each}
      {#if sourceExe && !apps.some((a) => a.exe === sourceExe)}
        <Check radio checked label={sourceExe} hint="not running" onchange={() => {}} />
      {/if}
      <div class="row">
        <input type="text" placeholder="other app: name.exe" bind:value={exe} spellcheck="false" aria-label="Other app executable" />
        <button class="btn" disabled={!exe.trim()} onclick={() => { saveSettings({ source: { kind: "process", exe: exe.trim().toLowerCase() } }); exe = ""; }}>use</button>
        <button class="btn" onclick={loadApps}>refresh</button>
      </div>
      <p class="comment">Capturing one app keeps notifications and music out. Browsers capture all their tabs.</p>

      <h4>you</h4>
      <Check checked={s.mic} label="Transcribe my microphone too" hint="gives Claude both sides" onchange={(v) => saveSettings({ mic: v })} />

      <h4>send questions to Claude</h4>
      <Check radio checked={s.trigger === "auto"} label="Automatically" hint="every question someone asks" onchange={() => saveSettings({ trigger: "auto" })} />
      <Check radio checked={s.trigger === "manual"} label="Only when I ask" hint="Ctrl+Shift+Enter" onchange={() => saveSettings({ trigger: "manual" })} />
    {:else if tab === "engine"}
      <h4>transcription</h4>
      <Check radio checked={s.engine === "deepgram"} label="Deepgram" hint="cloud, live partials, ~300 ms" onchange={() => saveSettings({ engine: "deepgram" })} />
      <Check radio checked={s.engine === "whisper"} label="Whisper" hint="on this PC, nothing leaves it, ~1 s per sentence" onchange={() => saveSettings({ engine: "whisper" })} />

      <h4>language</h4>
      <div class="inline">
        {#each [["multi", "Spanish + English"], ["es", "Spanish"], ["en", "English"]] as [v, l] (v)}
          <Check radio checked={s.language === v} label={l} onchange={() => saveSettings({ language: v as "multi" | "es" | "en" })} />
        {/each}
      </div>

      <h4>deepgram api key <span class={ui.hasKey ? "ok" : "warn"}>{ui.hasKey ? "stored" : "missing"}</span></h4>
      <div class="row">
        <input type="password" placeholder={ui.hasKey ? "Stored. Type to replace." : "paste the key"} bind:value={key} spellcheck="false" aria-label="Deepgram API key" />
        <button class="btn" disabled={keyBusy || !key.trim()} onclick={saveKey}>save</button>
        {#if ui.hasKey}<button class="btn danger" disabled={keyBusy} onclick={() => { key = ""; saveKey(); }}>remove</button>{/if}
      </div>
      {#if keyMsg}<p class:err={keyMsg.startsWith("E:")} class="comment">{keyMsg}</p>{/if}
      <p class="comment">Free credit at console.deepgram.com. The key is encrypted with Windows (DPAPI).</p>

      <h4>whisper model</h4>
      {#each models as m (m.name)}
        <div class="model">
          <Check radio checked={s.whisper_model === m.name} disabled={!m.downloaded} label={m.name} hint={`${m.mb} MB · ${m.note}`} onchange={() => saveSettings({ whisper_model: m.name })} />
          <span class="act">
            {#if m.downloaded}<span class="ok">ready</span>
            {:else if progress[m.name] !== undefined}<span class="warn">{typeof progress[m.name] === "number" ? `${progress[m.name]}%` : progress[m.name]}</span>
            {:else}<button class="btn" onclick={() => { progress[m.name] = 0; api.modelDownload(m.name); }}>download</button>{/if}
          </span>
        </div>
      {/each}
    {:else if tab === "claude"}
      <h4>fastest: channel <span class="comment">(questions are pushed to Claude)</span></h4>
      {#if mcp}
        <p class="comment">1. Add Umbra to Claude Code once:</p>
        <div class="cmd"><code>{mcp.channel_add}</code><button class="btn" onclick={() => copy(mcp!.channel_add)}>copy</button></div>
        <p class="comment">2. Start Claude with the channel on:</p>
        <div class="cmd"><code>{mcp.channel_run}</code><button class="btn" onclick={() => copy(mcp!.channel_run)}>copy</button></div>

        <h4>or: plain MCP <span class="comment">(Claude loops wait → answer)</span></h4>
        <div class="cmd"><code>{mcp.http_add}</code><button class="btn" onclick={() => copy(mcp!.http_add)}>copy</button></div>
        <p class="comment">Then tell Claude: "{mcp.http_prompt}"</p>
        <p class="comment">MCP server: <span class={ui.status.mcp === "ok" ? "ok" : "err"}>{ui.status.mcp}</span> on 127.0.0.1:{s.port}</p>
      {/if}
    {:else}
      <h4>stealth</h4>
      <Check checked={s.hide_from_capture} label="Hide from screen sharing and recordings" hint="Meet, Teams, Zoom, OBS see through it" onchange={(v) => saveSettings({ hide_from_capture: v })} />
      <Check checked={s.tray} label="Tray icon" hint="off: only the hotkeys open Umbra" onchange={(v) => saveSettings({ tray: v })} />
      <Check checked={ui.clickThrough} label="Click-through" hint="Ctrl+Shift+X turns it off" onchange={(v) => api.clickThrough(v)} />
      <h4>opacity <span class="comment">{s.opacity}%</span></h4>
      <input class="range" type="range" min="30" max="100" step="1" value={s.opacity} oninput={(e) => saveSettings({ opacity: Number(e.currentTarget.value) })} aria-label="Background opacity" />
      <h4>quit</h4>
      <p class="comment">Closing hides the window; Umbra keeps listening. <button class="btn danger" onclick={() => api.quit()}>quit Umbra</button></p>
    {/if}
  </div>
</Float>

<style>
  .tabs {
    display: flex;
    gap: 2px;
    border-bottom: 1px solid var(--separator);
    margin-bottom: 6px;
  }
  .tabs button {
    padding: 0 8px;
    color: var(--comment);
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
  }
  .tabs button:hover {
    color: var(--fg);
  }
  .tabs button.active {
    color: var(--fg-strong);
    border-bottom-color: var(--identifier);
    font-weight: 700;
  }
  .tabs button:focus-visible {
    outline: 1px solid var(--identifier);
  }
  h4 {
    margin: 10px 0 2px;
    font-size: inherit;
    color: var(--function);
    font-weight: 700;
  }
  h4:first-child {
    margin-top: 2px;
  }
  p {
    margin: 2px 0;
  }
  .row {
    display: flex;
    gap: 4px;
    align-items: center;
    margin: 4px 0;
  }
  .inline {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
  }
  .model {
    display: grid;
    grid-template-columns: 1fr max-content;
    gap: 8px;
  }
  .cmd {
    display: grid;
    grid-template-columns: 1fr max-content;
    gap: 6px;
    align-items: start;
    background: var(--cursorline);
    padding: 3px 4px 3px 7px;
    margin: 2px 0 4px;
  }
  .cmd code {
    color: var(--string);
    word-break: break-all;
    user-select: text;
  }
  .range {
    width: 100%;
    accent-color: var(--identifier);
  }
</style>
