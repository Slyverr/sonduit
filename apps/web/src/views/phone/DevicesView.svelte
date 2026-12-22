<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle, Monitor, Trash2 } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { link } from '$lib/phone/link.svelte.js';
  import { statusKey, statusTone } from '$lib/utils.js';
</script>

<div class="stack has-fab">
  <div class="flex flex-col gap-2">
    <span class="t-section px-1">{$t('devices.pairedDesktop')}</span>
    {#if link.host === null}
      <Card class="empty">
        <div class="t-title">{$t('devices.noDesktops')}</div>
        <p class="t-sub">{$t('devices.noDesktopsHint')}</p>
      </Card>
    {:else if link.host}
      <Card>
        <div class="row">
          <div class="row-main">
            <IconTile icon={Monitor} tone={statusTone(link.state)} />
            <div class="text-stack">
              <div class="t-title truncate">{link.host}</div>
              <div class="flex items-center gap-2 t-sub">
                <StatusDot tone={statusTone(link.state)} />
                <span class="truncate">{$t(statusKey(link.state))}</span>
              </div>
            </div>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            {#if link.state === 'disconnected'}
              <Button size="sm" onclick={() => link.connect()}>{$t('common.connect')}</Button>
            {:else}
              <Button variant="destructive" size="sm" onclick={() => link.disconnect()}>{$t('common.disconnect')}</Button>
            {/if}
            <Button
              variant="ghost"
              size="icon"
              title={$t('devices.forgetDesktop')}
              aria-label={$t('devices.forgetNamed', { values: { name: link.host } })}
              class="text-muted-foreground hover:text-destructive"
              onclick={() => link.forget()}
            >
              <Trash2 class="w-4 h-4" />
            </Button>
          </div>
        </div>
      </Card>
    {/if}
    {#if link.error}
      <Notice tone="danger" icon={AlertCircle}>{link.error}</Notice>
    {/if}
  </div>
</div>
