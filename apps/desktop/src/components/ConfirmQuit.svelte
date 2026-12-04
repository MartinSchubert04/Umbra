<!-- Confirmacion antes de cerrar Umbra del todo (la cruz de la barra y Quit de Settings).
     Cerrar no es esconder: se va el proceso, los atajos globales y el MCP de Claude Code.
     Esc o click afuera cancela; el foco arranca en Cancel para que un Enter no cierre. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { Power } from "@lucide/svelte";
  import { api } from "../lib/api";
  import { ui } from "../lib/state.svelte";

  let cancelBtn = $state<HTMLButtonElement>();
  let box = $state<HTMLDivElement>();

  onMount(() => cancelBtn?.focus());

  function close() {
    ui.confirmQuit = false;
  }

  // El foco no se escapa del cartel con Tab.
  function trap(e: KeyboardEvent) {
    if (e.key !== "Tab" || !box) return;
    const items = [...box.querySelectorAll<HTMLElement>("button")];
    const i = items.indexOf(document.activeElement as HTMLElement);
    const next = (i + (e.shiftKey ? -1 : 1) + items.length) % items.length;
    items[next]?.focus();
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="box" bind:this={box} role="alertdialog" aria-modal="true" aria-labelledby="quit-title" aria-describedby="quit-desc" tabindex="-1" onkeydown={trap}>
    <h2 id="quit-title">Quit Umbra?</h2>
    <p id="quit-desc" class="muted">
      {#if ui.status.listening}It stops listening and{:else}It{/if} closes completely: no tray icon, no
      shortcuts, and Claude Code loses the connection. To keep it running, use – to hide it instead.
    </p>
    <div class="actions">
      <button class="btn" bind:this={cancelBtn} onclick={close}>Cancel</button>
      <button class="btn danger solid" onclick={() => api.quit()}><Power size={13} /> Quit</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: grid;
    place-items: center;
    padding: 16px;
    background: rgb(0 0 0 / 0.55);
    animation: fade 0.15s ease-out;
  }
  .box {
    width: min(340px, 100%);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--float);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--pop-shadow);
    outline: none;
    animation: rise 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
  }
  p {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.98);
    }
  }
</style>
