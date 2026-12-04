<!-- La transcripcion: un buffer con numeros de linea relativos y un signo por quien habla.
     Sigue al final salvo que se haya subido a leer algo. -->
<script lang="ts">
  import { ui } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { run } from "../lib/state.svelte";

  let { el = $bindable() }: { el?: HTMLDivElement } = $props();
  let follow = $state(true);

  function onScroll() {
    if (el) follow = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  }

  $effect(() => {
    void ui.lines.length;
    void ui.partial.them;
    void ui.partial.me;
    if (follow && el) queueMicrotask(() => el && (el.scrollTop = el.scrollHeight));
  });

  const total = $derived(ui.lines.length);
</script>

<section class="pane">
  <header class="winbar" data-tauri-drag-region>
    <span class="tag">transcript</span>
    <span class="comment" data-tauri-drag-region>{total} lines</span>
    <span class="fill" data-tauri-drag-region></span>
    <button class="btn" onclick={() => run(() => api.clear())} title="Clear transcript and answer (:clear)">clear</button>
  </header>
  <div class="body" bind:this={el} onscroll={onScroll}>
    {#each ui.lines as l, i (l.id)}
      <div class="row" title={`Ask Claude about this line`}>
        <span class="nr">{total - i}</span>
        <span class="sign {l.speaker}">▎</span>
        <button class="text" ondblclick={() => run(() => api.ask(l.text), "asked")}>{l.text}</button>
      </div>
    {/each}
    {#each ["them", "me"] as const as who (who)}
      {#if ui.partial[who]}
        <div class="row partial">
          <span class="nr">~</span>
          <span class="sign {who}">▎</span>
          <span class="text">{ui.partial[who]}</span>
        </div>
      {/if}
    {/each}
    {#if !total && !ui.partial.them && !ui.partial.me}
      <div class="row comment"><span class="nr">~</span><span class="sign"></span><span class="text">
        {ui.status.listening ? "listening…" : "not listening (Ctrl+Shift+L)"}
      </span></div>
    {/if}
  </div>
</section>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .winbar {
    display: flex;
    gap: 8px;
    padding: 0 0 0 8px;
    height: 20px;
    line-height: 20px;
    background: var(--statusline-nc-bg);
    white-space: nowrap;
  }
  .tag {
    color: var(--function);
    font-weight: 700;
  }
  .fill {
    flex: 1;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 2px 0 4px;
  }
  .row {
    display: grid;
    grid-template-columns: 3.5ch 1ch 1fr;
    gap: 0 4px;
    align-items: start;
  }
  @media (hover: hover) and (pointer: fine) {
    .row:hover {
      background: var(--cursorline);
    }
  }
  .nr {
    color: var(--linenr);
    text-align: right;
  }
  .sign.them {
    color: var(--them);
  }
  .sign.me {
    color: var(--me);
  }
  .text {
    text-align: left;
    padding-right: 8px;
    cursor: text;
    user-select: text;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .partial .text {
    color: var(--comment);
    font-style: italic;
  }
</style>
