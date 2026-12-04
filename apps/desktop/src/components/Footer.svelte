<!-- Abajo: el campo para preguntarle algo a Claude (vacio = sobre lo ultimo que se dijo) y
     el estado: que se escucha, motor, MCP, actualizacion o el ultimo aviso. -->
<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ArrowUp, Download } from "@lucide/svelte";
  import { api } from "../lib/api";
  import { run, ui } from "../lib/state.svelte";

  let text = $state("");

  const source = $derived(ui.settings?.source.kind === "process" ? ui.settings.source.exe.replace(/\.exe$/i, "") : "System audio");
  const engine = $derived(ui.settings?.engine === "whisper" ? `Whisper ${ui.settings.whisper_model}` : "Deepgram");
  const mcpOk = $derived(ui.status.mcp === "ok");

  async function send(e: SubmitEvent) {
    e.preventDefault();
    const q = text.trim();
    await run(() => api.ask(q || undefined), "Sent to Claude");
    text = "";
  }

  function resize(e: PointerEvent) {
    e.preventDefault();
    getCurrentWindow().startResizeDragging("SouthEast");
  }
</script>

<footer class="foot">
  <form class="ask" onsubmit={send}>
    <input bind:value={text} placeholder="Ask Claude…" title="Empty: asks about what was just said" spellcheck="false" aria-label="Question for Claude" />
    <button class="btn primary" type="submit" title="Send (Enter). Ctrl+Shift+Enter asks from anywhere.">
      <ArrowUp size={14} /> Ask
    </button>
  </form>
  <div class="status" data-tauri-drag-region>
    {#if ui.message}
      <span class="msg ellipsis" class:err={ui.messageKind === "error"} title={ui.message}>{ui.message}</span>
    {:else}
      <span class="chip" title="What Umbra listens to">{source}{ui.settings?.mic ? " + mic" : ""}</span>
      <span class="chip" title="Transcription engine">{engine}</span>
      <span class="chip" class:ok={mcpOk} class:bad={!mcpOk} title={`MCP: ${ui.status.mcp}`}>MCP</span>
    {/if}
    <span class="grow" data-tauri-drag-region></span>
    {#if ui.update?.status === "ready"}
      <button class="chip upd" onclick={() => run(() => api.updateNow())} title="Installs by itself when you stop listening. Click to install now (restarts Umbra).">
        <Download size={11} /> Update {ui.update.version}
      </button>
    {/if}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span class="grip" onpointerdown={resize} title="Resize"></span>
  </div>
</footer>

<style>
  .foot {
    padding: 8px 8px 0;
  }
  .ask {
    display: flex;
    gap: 6px;
  }
  .ask .btn {
    height: 34px;
    gap: 5px;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 32px;
    min-width: 0;
  }
  .msg {
    font-size: 12px;
    color: var(--text-2);
    min-width: 0;
  }
  .msg.err {
    color: var(--danger);
  }
  .upd {
    cursor: pointer;
    color: var(--accent-ink);
    background: var(--accent);
    border-color: transparent;
  }
  /* Agarre para agrandar: dos rayitas en la esquina, como el de un textarea. */
  .grip {
    width: 14px;
    height: 14px;
    flex: none;
    margin-right: -2px;
    cursor: se-resize;
    background: linear-gradient(
      135deg,
      transparent 0 52%,
      var(--text-3) 52% 58%,
      transparent 58% 70%,
      var(--text-3) 70% 76%,
      transparent 76%
    );
  }
</style>
