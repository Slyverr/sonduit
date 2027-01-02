// The host's pairing window: a PIN that is accepted for a short while.
import QRCode from 'qrcode';
import { PAIR_SCHEME } from '../config.ts';
import { formatHostPort, pairLink } from '../pairlink.ts';
import * as shell from '../shell.ts';
import * as api from './api.ts';
import type { PairingStart } from './api.ts';

export interface PairingSession extends PairingStart {
  left: number;
  code: string;
}

/** The code a phone's camera reads; empty when the computer has no address to put in it. */
async function codeFor({ addresses, pin, publicKey }: PairingStart) {
  if (!addresses.length) return '';
  const { port } = new URL(await shell.hostUrl());
  const link = pairLink({ address: formatHostPort(addresses[0], Number(port)), pin, key: publicKey }, PAIR_SCHEME);
  return QRCode.toDataURL(link, { margin: 1, width: 256 });
}

class Pairing {
  /** `{ pin, addresses, expiresIn, left, code }` while pairing is open. */
  session = $state<PairingSession | null>(null);
  /** Name of the device that paired during the last window. */
  paired = $state('');
  error = $state('');
  #timer: ReturnType<typeof setInterval> | undefined;

  async start() {
    this.#end();
    this.paired = '';
    this.error = '';
    try {
      const started = await api.startPairing();
      this.session = { ...started, left: started.expiresIn, code: await codeFor(started) };
      this.#timer = setInterval(() => this.#tick(), 1000);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  async stop() {
    this.#end();
    await api.stopPairing().catch((e) => (this.error = e instanceof Error ? e.message : String(e)));
  }

  async #tick() {
    if (!this.session) return;
    this.session.left -= 1;
    const status = await api.pairingStatus().catch(() => null);
    if (status?.paired) this.paired = status.paired;
    if (status?.paired || status?.open === false || (this.session?.left ?? 0) <= 0) this.#end();
  }

  #end() {
    clearInterval(this.#timer);
    this.session = null;
  }
}

export const pairing = new Pairing();
