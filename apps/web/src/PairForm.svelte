<script>
  import * as shell from './shell.js';

  let { onpaired } = $props();

  let address = $state('');
  let pin = $state('');
  let name = $state('Phone');
  let busy = $state(false);
  let error = $state('');

  async function submit(event) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      onpaired(await shell.pair(address, pin, name));
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
</script>

<p>Run <code>sonduit pair</code> on your computer, then enter what it shows.</p>

<form onsubmit={submit}>
  <label>
    Computer's address
    <input bind:value={address} placeholder="192.168.1.20" inputmode="url" autocapitalize="off" required />
  </label>
  <label>
    PIN
    <input bind:value={pin} inputmode="numeric" autocomplete="one-time-code" maxlength="6" required />
  </label>
  <label>
    Name of this phone
    <input bind:value={name} required />
  </label>
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  <button class="primary" disabled={busy}>{busy ? 'Pairing…' : 'Pair'}</button>
</form>
