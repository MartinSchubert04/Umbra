<!-- La statusline: modo, si escucha, que escucha, motor, latencia de Claude, MCP. Sirve
     tambien para arrastrar la ventana; la esquina derecha la agranda. -->
<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ui, toggleListen, run } from "../lib/state.svelte";
  import { api } from "../lib/api";

  const source = $derived(ui.settings?.source.kind === "process" ? ui.settings.source.exe : "system");
  const engine = $derived(ui.settings?.engine ?? "");
  // Nivel en 0..5 barras (escala logaritmica: la voz anda entre -45 y -10 dB).
  const bars = $derived.by(() => {
    const db = 20 * Math.log10(Math.max(ui.level.them, 1e-5));
    return Math.max(0, Math.min(5, Math.round((db + 50) / 8)));
  });
  const themState = $derived(ui.status.them);
  const problem = $derived(ui.status.listening && themState && themState !== "listening" ? themState : "");
  const latency = $derived(ui.answer.latency_ms != null ? `${(ui.answer.latency_ms / 1000).toFixed(1)}s` : "");

  function resize(e: PointerEvent) {
    e.preventDefault();
    getCurrentWindow().startResizeDragging("SouthEast");
  }
</script>

<footer class="statusline" data-tauri-drag-region>
  <span class="mode {ui.mode.toLowerCase()}" data-tauri-drag-region>{ui.mode}</span>
  <button class="rec" class:on={ui.status.listening} onclick={toggleListen} title="Start / stop listening (Ctrl+Shift+L)">
    {ui.status.listening ? "● REC" : "○ idle"}
  </button>
  {#if ui.status.listening}
    <span class="meter" aria-label="level">{"▁▂▃▅▇".slice(0, bars).padEnd(5, " ")}</span>
  {/if}
  <span class="seg" data-tauri-drag-region>{source}</span>
  {#if ui.settings?.mic}<span class="seg" data-tauri-drag-region>+mic</span>{/if}
  <span class="fill" data-tauri-drag-region>
    {#if problem}<span class="problem">{problem}</span>{/if}
  </span>
  {#if ui.update?.status === "ready"}
    <button class="seg upd" onclick={() => run(() => api.updateNow())} title="Installs by itself when you stop listening. Click to install now (restarts Umbra).">update {ui.update.version}</button>
  {/if}
  {#if ui.clickThrough}<span class="seg ct">click-through</span>{/if}
  <span class="seg" data-tauri-drag-region>{engine}</span>
  {#if latency}<span class="seg" title="From the question to Claude's first answer">claude {latency}</span>{/if}
  <span class="seg mcp" class:bad={ui.status.mcp !== "ok"} title={`MCP: ${ui.status.mcp}`}>mcp</span>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span class="grip" onpointerdown={resize} title="Resize">◢</span>
</footer>

<style>
  .statusline {
    display: flex;
    align-items: stretch;
    height: 20px;
    line-height: 20px;
    background: var(--statusline-bg);
    color: var(--statusline-fg);
    white-space: nowrap;
    overflow: hidden;
  }
  .mode {
    padding: 0 8px;
    font-weight: 700;
    background: var(--mode-normal);
    color: var(--mode-ink);
  }
  .mode.insert {
    background: var(--mode-insert);
  }
  .mode.command {
    background: var(--mode-command);
  }
  .rec {
    padding: 0 8px;
    color: var(--statusline-fg);
  }
  .rec.on {
    background: var(--diag-error);
    color: var(--mode-ink);
    font-weight: 700;
  }
  .meter {
    padding: 0 4px;
    white-space: pre;
  }
  .seg {
    padding: 0 6px;
  }
  .seg + .seg {
    border-left: 1px solid color-mix(in srgb, var(--statusline-fg) 30%, transparent);
  }
  .fill {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    padding: 0 6px;
  }
  .problem {
    font-style: italic;
  }
  .ct {
    background: var(--todo);
  }
  .upd {
    color: var(--mode-ink);
    background: var(--mode-insert);
  }
  .mcp.bad {
    text-decoration: line-through;
  }
  .grip {
    padding: 0 4px;
    cursor: se-resize;
  }
</style>
