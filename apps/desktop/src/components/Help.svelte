<!-- `?` o `:help`: teclas, atajos globales y comandos. -->
<script lang="ts">
  import Float from "./Float.svelte";
  import { ui } from "../lib/state.svelte";
  import { HELP } from "../lib/commands";

  const KEYS: [string, string][] = [
    ["i", "type your own question for Claude"],
    [":", "command line"],
    ["a", "ask Claude about what was just said"],
    ["j / k", "scroll the answer"],
    ["J / K", "scroll the transcript"],
    ["gg / G", "top / bottom of the answer"],
    ["s", "settings"],
    ["q", "hide the window"],
    ["dbl-click a line", "ask Claude about that line"],
  ];
</script>

<Float title="help">
  <h3>keys (window focused)</h3>
  <dl>
    {#each KEYS as [k, d] (k)}<dt>{k}</dt><dd>{d}</dd>{/each}
  </dl>
  <h3>global hotkeys</h3>
  <dl>
    {#each ui.hotkeys as h (h.keys)}
      <dt class:err={ui.busyHotkeys.includes(h.keys)}>{h.keys}</dt><dd>{h.action}{ui.busyHotkeys.includes(h.keys) ? " (taken by another app)" : ""}</dd>
    {/each}
  </dl>
  <h3>commands</h3>
  <dl>
    {#each HELP as [k, d] (k)}<dt>{k}</dt><dd>{d}</dd>{/each}
  </dl>
</Float>

<style>
  h3 {
    margin: 10px 0 2px;
    font-size: inherit;
    color: var(--function);
  }
  h3:first-child {
    margin-top: 4px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0 12px;
    margin: 0;
  }
  dt {
    color: var(--todo);
  }
  dt.err {
    color: var(--diag-error);
  }
  dd {
    margin: 0;
  }
</style>
