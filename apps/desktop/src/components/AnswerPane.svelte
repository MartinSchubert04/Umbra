<!-- La respuesta de Claude, con su pregunta arriba como winbar. Se scrollea con j/k o con
     Ctrl+Shift+flechas desde cualquier lado (evento `scroll`). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { ui } from "../lib/state.svelte";
  import { render } from "../lib/md";

  let { el = $bindable() }: { el?: HTMLDivElement } = $props();

  const html = $derived(render(ui.answer.text));
  const waiting = $derived(ui.askedAt > 0);
  let dots = $state(0);

  onMount(() => {
    const t = setInterval(() => (dots = (dots + 1) % 4), 300);
    const un = listen<number>("scroll", (e) => el?.scrollBy({ top: e.payload * 80 }));
    return () => {
      clearInterval(t);
      un.then((f) => f());
    };
  });

  // Respuesta nueva: arriba de todo.
  $effect(() => {
    void ui.answer.ask_id;
    el?.scrollTo({ top: 0 });
  });
</script>

<section class="pane">
  <header class="winbar" data-tauri-drag-region>
    <span class="tag">answer</span>
    {#if ui.lastAsk}
      <span class="q" title={ui.lastAsk.question} data-tauri-drag-region>{ui.lastAsk.question}</span>
    {:else}
      <span class="q comment" data-tauri-drag-region>no question yet</span>
    {/if}
    {#if waiting}<span class="wait">claude{".".repeat(dots)}</span>{:else if ui.answer.text && !ui.answer.done}<span class="wait">…</span>{/if}
  </header>
  <div class="body" bind:this={el}>
    {#if ui.answer.text}
      <!-- md.ts escapa todo antes de armar las etiquetas -->
      <div class="md">{@html html}</div>
    {:else}
      <div class="empty comment">
        <p>~</p>
        <p>~ Claude's answers show up here.</p>
        <p>~ <span class="mono-key">Ctrl+Shift+L</span> listen · <span class="mono-key">Ctrl+Shift+Enter</span> ask · <span class="mono-key">?</span> help</p>
        <p>~</p>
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
  .winbar {
    display: flex;
    gap: 8px;
    padding: 0 8px;
    height: 20px;
    line-height: 20px;
    background: var(--statusline-nc-bg);
    white-space: nowrap;
    overflow: hidden;
  }
  .tag {
    color: var(--function);
    font-weight: 700;
  }
  .q {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg);
  }
  .wait {
    color: var(--todo);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 10px 10px;
    user-select: text;
    cursor: text;
  }
  .empty p {
    margin: 0;
  }
  .md {
    color: var(--fg-strong);
    font-size: calc(var(--font-size) + 1px);
  }
  .md :global(p) {
    margin: 0 0 8px;
  }
  .md :global(ul),
  .md :global(ol) {
    margin: 0 0 8px;
    padding-left: 18px;
  }
  .md :global(li::marker) {
    color: var(--identifier);
  }
  .md :global(strong) {
    color: var(--identifier);
  }
  .md :global(em) {
    color: var(--comment);
  }
  .md :global(code) {
    color: var(--string);
  }
  .md :global(pre) {
    margin: 0 0 8px;
    padding: 6px 8px;
    background: var(--float-bg);
    border-left: 2px solid var(--separator);
    overflow-x: auto;
    white-space: pre;
  }
</style>
