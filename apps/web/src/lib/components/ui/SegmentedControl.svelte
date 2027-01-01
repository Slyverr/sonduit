<script lang="ts">
  // Segmented picker. options: [{ id, label, sub?, icon? }]. Look comes from `.seg` / `.seg-item`.
  let { options, value, onchange } = $props();
</script>

<div class="seg" style:grid-template-columns="repeat({options.length}, minmax(0, 1fr))">
  {#each options as o (o.id)}
    <button
      type="button"
      class="seg-item {o.sub ? 'seg-stack' : ''}"
      data-active={value === o.id}
      aria-pressed={value === o.id}
      onclick={() => onchange?.(o.id)}
    >
      {#if o.icon}<o.icon class="w-3.5 h-3.5" />{/if}
      <span>{o.label}</span>
      {#if o.sub}<span class="seg-sub">{o.sub}</span>{/if}
    </button>
  {/each}
</div>
