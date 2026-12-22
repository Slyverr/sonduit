<script>
  import { ArrowRight } from 'lucide-svelte';
  import Switch from './Switch.svelte';
  import IconTile from './IconTile.svelte';

  // One audio channel (mic or speaker): status row + live level bar. The volume sliders are placed by
  // the view, so the phone can share one "Controls" handle between both channels.
  let {
    icon,
    offIcon,
    tone = 'primary', // 'success' | 'primary'
    title,
    from, // route label shown under the title: "from → to"
    to,
    enabled = $bindable(false),
    onToggle,
    connected = false,
    pct = 0,
    scale = 0,
    meter = true,
    blocked = '', // why the channel cannot be used, shown instead of the route
  } = $props();

  const on = $derived(enabled && !blocked);
  const glyph = $derived(on ? icon : (offIcon ?? icon));
  const barTone = { success: 'bg-success', primary: 'bg-primary' };
  const textTone = { success: 'text-success', primary: 'text-primary' };
</script>

<div class="flex flex-col">
  <div class="p-4 flex flex-col gap-3">
    <div class="flex items-center gap-3">
      <div class="row-main flex-1">
        <IconTile icon={glyph} tone={on ? tone : 'muted'} />
        <div class="text-stack">
          <div class="t-title">{title}</div>
          {#if blocked}
            <div class="t-sub truncate text-warning">{blocked}</div>
          {:else}
            <div class="t-sub route">
              <span class="truncate">{from}</span>
              <ArrowRight class="route-arrow" aria-hidden="true" />
              <span class="truncate">{to}</span>
            </div>
          {/if}
        </div>
      </div>

      {#if blocked}
        <Switch checked={false} disabled />
      {:else}
        <Switch bind:checked={enabled} onCheckedChange={onToggle} />
      {/if}
    </div>

    <!-- Live level: bar + percent. "Off" is already said by the switch and the muted icon. -->
    {#if meter}
      <div class="flex items-center gap-3">
        <div class="vu-track flex-1">
          <div class="vu-fill {barTone[tone]}" style:transform="scaleX({scale})"></div>
        </div>
        <span class="text-xs t-mono w-10 text-end {textTone[tone]}">
          {on && connected ? `${Math.round(pct)}%` : ''}
        </span>
      </div>
    {/if}
  </div>
</div>
