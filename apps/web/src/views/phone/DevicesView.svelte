<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle, Monitor, Plus, Trash2 } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { link } from '$lib/phone/link.svelte.js';
  import { reveal } from '$lib/motion.js';
  import { ui } from '$lib/ui.svelte.js';
  import { statusKey, statusTone } from '$lib/utils.js';
</script>

<div class="stack has-fab">
  <div class="flex flex-col gap-2">
    <span class="t-section px-1">{$t('devices.pairedDesktops')}</span>
    {#if link.host === null}
      <Card class="empty">
        <div class="t-title">{$t('devices.noDesktops')}</div>
        <p class="t-sub">{$t('devices.noDesktopsHint')}</p>
      </Card>
    {:else}
      {#each link.computers?.all ?? [] as computer (computer.id)}
        {@const state = computer.id === link.computers.selected ? link.state : 'disconnected'}
        <div transition:reveal>
          <Card>
            <div class="row">
              <div class="row-main">
                <IconTile icon={Monitor} picture={link.pictures[computer.id]?.image} tone={statusTone(state)} />
                <div class="text-stack">
                  <div class="t-title truncate">{computer.name}</div>
                  <div class="flex items-center gap-2 t-sub">
                    <StatusDot tone={statusTone(state)} />
                    <span class="truncate">{$t(statusKey(state))}</span>
                  </div>
                </div>
              </div>
              <div class="flex items-center gap-2 shrink-0">
                {#if state === 'disconnected'}
                  <Button size="sm" onclick={() => link.connectTo(computer.id)}>{$t('common.connect')}</Button>
                {:else}
                  <Button variant="destructive" size="sm" onclick={() => link.disconnect()}>{$t('common.disconnect')}</Button>
                {/if}
                <Button
                  variant="ghost"
                  size="icon"
                  title={$t('devices.forgetDesktop')}
                  aria-label={$t('devices.forgetNamed', { values: { name: computer.name } })}
                  class="text-muted-foreground hover:text-destructive"
                  onclick={() => (ui.forget = { name: computer.name, run: () => link.forget(computer.id) })}
                >
                  <Trash2 class="w-4 h-4" />
                </Button>
              </div>
            </div>
          </Card>
        </div>
      {/each}
      {#if link.computers}
        <Button variant="secondary" class="w-full" onclick={() => (ui.pairSheet = true)}>
          <Plus class="w-4 h-4" />
          {$t('devices.pairSheetTitle')}
        </Button>
      {/if}
    {/if}
    {#if link.error}
      <Notice tone="danger" icon={AlertCircle}>{link.error}</Notice>
    {/if}
  </div>
</div>
