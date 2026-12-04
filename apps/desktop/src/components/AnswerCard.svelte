<!-- La respuesta de Claude, con la pregunta arriba. Ctrl+Shift+flechas la scrollean desde
     cualquier lado (evento `scroll` de los atajos globales). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { Copy, LoaderCircle, Sparkles } from "@lucide/svelte";
  import { api } from "../lib/api";
  import { run, ui } from "../lib/state.svelte";
  import { render } from "../lib/md";

  let el: HTMLDivElement | undefined = $state();

  const html = $derived(render(ui.answer.text));
  const waiting = $derived(ui.askedAt > 0);
  const writing = $derived(!!ui.answer.text && !ui.answer.done);
  const latency = $derived(ui.answer.latency_ms != null ? `${(ui.answer.latency_ms / 1000).toFixed(1)} s` : "");

  onMount(() => {
    const un = listen<number>("scroll", (e) => el?.scrollBy({ top: e.payload * 80 }));
    return () => {
      un.then((f) => f());
    };
  });

  // Respuesta nueva: arriba de todo.
  $effect(() => {
    void ui.answer.ask_id;
    el?.scrollTo({ top: 0 });
  });
</script>

<section class="card pane">
  <header class="head">
    <span class="section-title">Answer</span>
    {#if waiting}
      <span class="chip"><LoaderCircle size={11} class="spin" /> Waiting for Claude</span>
    {:else if writing}
      <span class="chip"><LoaderCircle size={11} class="spin" /> Writing</span>
    {:else if latency}
      <span class="chip" title="From the question to Claude's first words">{latency}</span>
    {/if}
    <span class="grow"></span>
    {#if ui.answer.text}
      <button class="icon-btn" onclick={() => run(() => api.copy(ui.answer.text), "Copied")} title="Copy answer" aria-label="Copy answer">
        <Copy size={14} />
      </button>
    {/if}
  </header>
  {#if ui.lastAsk}
    <p class="q" title={ui.lastAsk.question}>{ui.lastAsk.question}</p>
  {/if}
  <div class="body" bind:this={el}>
    {#if ui.answer.text}
      <!-- md.ts escapa todo antes de armar las etiquetas -->
      <div class="md">{@html html}</div>
    {:else}
      <div class="empty">
        <Sparkles size={18} />
        <p>Claude's answers show up here.</p>
        <p class="faint">Start listening and every question in the meeting goes to Claude. Or ask your own below.</p>
      </div>
    {/if}
  </div>
</section>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
    padding: 0 6px 0 12px;
    flex: none;
  }
  .q {
    margin: 0 12px 6px;
    color: var(--text-2);
    font-size: 12px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    flex: none;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 2px 12px 12px;
    user-select: text;
    cursor: text;
    overscroll-behavior: contain;
  }
  .empty {
    height: 100%;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 4px;
    text-align: center;
    color: var(--text-2);
    padding: 12px;
    cursor: default;
    text-wrap: balance;
  }
  .empty p {
    margin: 0;
  }
  .empty .faint {
    font-size: 12px;
    max-width: 34ch;
  }
  .md {
    color: var(--text);
    font-size: 13.5px;
    line-height: 1.55;
    text-wrap: pretty;
  }
  .md :global(p) {
    margin: 0 0 9px;
  }
  .md :global(ul),
  .md :global(ol) {
    margin: 0 0 9px;
    padding-left: 18px;
  }
  .md :global(li) {
    margin-bottom: 2px;
  }
  .md :global(li::marker) {
    color: var(--text-3);
  }
  .md :global(strong) {
    color: #f0f0f0;
    font-weight: 700;
  }
  .md :global(em) {
    color: var(--text-2);
  }
  .md :global(code) {
    background: var(--panel-2);
    border: var(--border) solid var(--line);
    padding: 0 4px;
    border-radius: 3px;
    font-size: 12.5px;
  }
  .md :global(pre) {
    margin: 0 0 9px;
    padding: 8px 10px;
    background: var(--bg-solid, #0c0c0c);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
    overflow-x: auto;
    white-space: pre;
    font-size: 12.5px;
  }
  .md :global(pre code) {
    background: none;
    border: 0;
    padding: 0;
  }
</style>
