<script lang="ts">
  import type { Snippet } from 'svelte';
  import { ArrowRight, type LucideIcon } from '@lucide/svelte';
  import Switch from './Switch.svelte';
  import IconTile from './IconTile.svelte';

  type Tone = 'success' | 'primary';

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
    paused = '', // why it carries no sound for now, shown there too; the switch keeps working
    hint, // a small explanation, beside the switch
  }: {
    icon: LucideIcon;
    offIcon?: LucideIcon;
    tone?: Tone;
    title: string;
    from: string;
    to: string;
    enabled?: boolean;
    onToggle?: (on: boolean) => unknown;
    connected?: boolean;
    pct?: number;
    scale?: number;
    meter?: boolean;
    blocked?: string;
    paused?: string;
    hint?: Snippet;
  } = $props();

  const on = $derived(enabled && !blocked);
  const glyph = $derived(on ? icon : (offIcon ?? icon));
  const barTone: Record<Tone, string> = { success: 'bg-success', primary: 'bg-primary' };
  const textTone: Record<Tone, string> = { success: 'text-success', primary: 'text-primary' };
</script>

<div class="flex flex-col">
  <div class="p-4 flex flex-col gap-3">
    <div class="flex items-center gap-3">
      <div class="row-main flex-1">
        <IconTile icon={glyph} tone={on ? tone : 'muted'} />
        <div class="text-stack">
          <div class="t-title">{title}</div>
          {#if blocked || paused}
            <div class="t-sub truncate text-warning">{blocked || paused}</div>
          {:else}
            <div class="t-sub route">
              <span class="truncate">{from}</span>
              <ArrowRight class="route-arrow" aria-hidden="true" />
              <span class="truncate">{to}</span>
            </div>
          {/if}
        </div>
      </div>

      {@render hint?.()}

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
          {on && connected ? `${Math.round(pct)}%` : '\xa0'}
        </span>
      </div>
    {/if}
  </div>
</div>
