<!-- Ventana flotante de Neovim: borde redondeado con titulo, encima del resto. Esc cierra. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { ui } from "../lib/state.svelte";

  let { title, children }: { title: string; children: Snippet } = $props();

  function key(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      ui.float = null;
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && (ui.float = null)} onkeydown={key}>
  <div class="float" role="dialog" aria-label={title} tabindex="-1">
    <div class="title"><span>╭─ {title} ─</span><button class="btn" onclick={() => (ui.float = null)} aria-label="Close">close</button></div>
    <div class="content">{@render children()}</div>
  </div>
</div>

<style>
  .scrim {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 8px;
    z-index: 10;
  }
  .float {
    width: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--float-bg);
    border: 1px solid var(--separator);
    border-radius: 6px;
    outline: none;
  }
  .title {
    display: flex;
    justify-content: space-between;
    padding: 2px 6px 2px 8px;
    color: var(--title);
    font-weight: 700;
  }
  .content {
    overflow-y: auto;
    padding: 4px 10px 10px;
  }
</style>
