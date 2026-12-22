// The host's pairing window: a PIN that is accepted for a short while.
import * as api from './api.js';

class Pairing {
  /** `{ pin, addresses, expiresIn, left }` while pairing is open. */
  session = $state(null);
  /** Name of the device that paired during the last window. */
  paired = $state('');
  error = $state('');
  #timer;

  async start() {
    this.#end();
    this.paired = '';
    this.error = '';
    try {
      const started = await api.startPairing();
      this.session = { ...started, left: started.expiresIn };
      this.#timer = setInterval(() => this.#tick(), 1000);
    } catch (e) {
      this.error = e.message;
    }
  }

  async stop() {
    this.#end();
    await api.stopPairing().catch((e) => (this.error = e.message));
  }

  async #tick() {
    if (!this.session) return;
    this.session.left -= 1;
    const status = await api.pairingStatus().catch(() => null);
    if (status?.paired) this.paired = status.paired;
    if (status?.paired || status?.open === false || this.session?.left <= 0) this.#end();
  }

  #end() {
    clearInterval(this.#timer);
    this.session = null;
  }
}

export const pairing = new Pairing();
