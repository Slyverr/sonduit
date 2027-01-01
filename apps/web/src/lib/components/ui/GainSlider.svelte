<script lang="ts">
  import { t } from 'svelte-i18n';
  // Labelled range slider (value shown as "1.0x"). Colour comes from a theme token.
  // Minimum is above zero on purpose: silence is the channel's on/off switch, not a gain of 0.
  // Tapping the value resets to unity (1.0x).
  let {
    label,
    value = $bindable(1),
    min = 0.1,
    max = 2,
    step = 0.1,
    color = 'primary',
    oninput,
    // false when an icon beside the slider already says what it is (the label stays for screen readers).
    showLabel = true,
  }: {
    label: string;
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    color?: string;
    oninput?: () => unknown;
    showLabel?: boolean;
  } = $props();

  $effect(() => {
    if (value < min) value = min;
    else if (value > max) value = max;
  });

  function reset() {
    value = 1;
    oninput?.();
  }
</script>

<div class="flex items-center gap-3 text-xs">
  <span class={showLabel ? 'w-14 text-muted-foreground shrink-0' : 'sr-only'}>{label}</span>
  <input
    type="range"
    {min}
    {max}
    {step}
    bind:value
    {oninput}
    aria-label={label}
    class="s-slider flex-1"
    style:--slider-color="var(--{color})"
  />
  <button
    type="button"
    class="w-10 text-end font-mono tabular-nums"
    aria-label={$t('live.resetGain')}
    title={$t('live.resetGain')}
    onclick={reset}
  >
    {Number(value).toFixed(1)}x
  </button>
</div>
