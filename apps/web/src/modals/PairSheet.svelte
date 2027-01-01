<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Info } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import Sheet from '$lib/components/ui/Sheet.svelte';
  import { deviceName } from '$lib/native.ts';
  import { link } from '$lib/phone/link.svelte.ts';
  import { ui } from '$lib/ui.svelte.ts';

  let address = $state('');
  let pin = $state('');
  let name = $state(deviceName() || 'Android Phone');
  let busy = $state(false);
  let error = $state('');
  /** The computer's key, when the details came from its code. */
  let key = $state<string | undefined>(undefined);

  $effect(() => {
    if (ui.pairSheet && ui.pairCode) {
      ({ address, pin, key } = ui.pairCode);
      ui.pairCode = null;
    } else if (!ui.pairSheet) {
      error = '';
      key = undefined;
    }
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      await link.pair(address, pin, name, key ?? '');
      ui.pairSheet = false;
      pin = '';
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
</script>

<Sheet bind:open={ui.pairSheet} title={$t('devices.pairSheetTitle')}>
  {#if key}
    <!-- The details came from a code or a link: pairing takes a knowing tap. -->
    <Notice tone="info" icon={Info}>{$t('devices.linkConfirmBody')}</Notice>
  {:else}
    <div class="t-sub">{$t('devices.pairSheetHint')}</div>
  {/if}

  <form class="flex flex-col gap-4" onsubmit={submit}>
    <div class="field-row">
      <div class="flex flex-1 flex-col gap-2">
        <label for="address-input" class="t-label">{$t('devices.ipLabel')}</label>
        <input
          id="address-input"
          bind:value={address}
          type="text"
          inputmode="url"
          autocapitalize="off"
          required
          placeholder="192.168.1.10"
          class="field"
          dir="ltr"
        />
      </div>

      <div class="flex flex-1 flex-col gap-2">
        <label for="name-input" class="t-label">{$t('devices.nameLabel')}</label>
        <input id="name-input" bind:value={name} type="text" maxlength="40" required class="field" />
      </div>
    </div>

    <div class="flex flex-col gap-2">
      <label for="pin-input" class="t-label">{$t('devices.pinLabel')}</label>
      <div class="flex gap-2">
        <input
          id="pin-input"
          bind:value={pin}
          type="text"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength="6"
          required
          placeholder="000000"
          class="field field-pin"
          dir="ltr"
        />
        <Button size="lg" type="submit" disabled={busy}>{$t('common.pair')}</Button>
      </div>
    </div>
  </form>

  {#if error}
    <div class="text-xs text-warning" role="alert">{error}</div>
  {/if}
</Sheet>
