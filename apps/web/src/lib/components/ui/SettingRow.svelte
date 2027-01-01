<script lang="ts">
  // Title + description on the left, control (switch, button, value) on the right.
  // Rules (DESIGN.md): title is one line (truncates), description is at most two lines, always present
  // so rows in a list keep one rhythm. `toggle` makes the whole row the tap target for the control
  // inside it (a <label> forwards the tap to its switch), so a 44px switch is never the only target.
  let { title, desc = '', toggle = false, children, class: className = '' } = $props();
</script>

{#snippet text()}
  <div class="text-stack">
    <div class="text-sm font-medium truncate">{title}</div>
    {#if desc}<div class="t-sub line-clamp-2">{desc}</div>{/if}
  </div>
{/snippet}

{#if toggle}
  <label class="row row-press {className}">
    {@render text()}
    {@render children?.()}
  </label>
{:else}
  <div class="row {className}">
    {@render text()}
    {@render children?.()}
  </div>
{/if}
