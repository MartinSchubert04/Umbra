<!-- La transcripcion: un punto de color por quien habla y "Ask" en cada frase para
     preguntarle a Claude por esa. Sigue al final salvo que se haya subido a leer algo. -->
<script lang="ts">
  import { ArrowUp } from "@lucide/svelte";
  import { api } from "../lib/api";
  import { run, ui } from "../lib/state.svelte";

  let el: HTMLDivElement | undefined = $state();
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
  const empty = $derived(!total && !ui.partial.them && !ui.partial.me);
</script>

<section class="card pane">
  <header class="head">
    <span class="section-title">Transcript</span>
    {#if total}<span class="faint count">{total}</span>{/if}
    <span class="grow"></span>
    {#if total}
      <button class="btn ghost sm" onclick={() => run(() => api.clear())} title="Clear the transcript and the answer">Clear</button>
    {/if}
  </header>
  <div class="body" bind:this={el} onscroll={onScroll}>
    {#each ui.lines as l (l.id)}
      <div class="line">
        <span class="who {l.speaker}" title={l.speaker === "them" ? "Them" : "You"}></span>
        <span class="text">{l.text}</span>
        <button class="btn sm ask" onclick={() => run(() => api.ask(l.text), "Sent to Claude")} title="Ask Claude about this">
          <ArrowUp size={12} /> Ask
        </button>
      </div>
    {/each}
    {#each ["them", "me"] as const as who (who)}
      {#if ui.partial[who]}
        <div class="line partial">
          <span class="who {who}"></span>
          <span class="text">{ui.partial[who]}</span>
        </div>
      {/if}
    {/each}
    {#if empty}
      <p class="empty faint">
        {ui.status.listening ? "Listening… what the others say shows up here." : "Not listening. Press Listen or Ctrl+Shift+L."}
      </p>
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
  .count {
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 6px 8px;
    overscroll-behavior: contain;
  }
  .line {
    display: grid;
    grid-template-columns: 7px 1fr auto;
    gap: 9px;
    align-items: start;
    padding: 4px 6px;
    border-radius: var(--radius-sm);
  }
  .who {
    width: 7px;
    height: 7px;
    margin-top: 6px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .who.them {
    background: var(--them);
  }
  .who.me {
    background: var(--me);
  }
  .text {
    min-width: 0;
    user-select: text;
    cursor: text;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .partial .text {
    color: var(--text-3);
    font-style: italic;
  }
  /* "Ask" aparece al pasar el mouse; con teclado, al llegarle el foco. */
  .ask {
    opacity: 0;
    transition: opacity 0.12s;
  }
  .ask:focus-visible {
    opacity: 1;
  }
  @media (hover: hover) and (pointer: fine) {
    .line:hover {
      background: var(--hover);
    }
    .line:hover .ask {
      opacity: 1;
    }
  }
  @media (hover: none) {
    .ask {
      opacity: 1;
    }
  }
  .empty {
    margin: 6px;
    font-size: 12px;
  }
</style>
