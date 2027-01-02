// The host running on this computer and the devices paired with it.
import * as api from './api.ts';
import type { HostHealth, PairedDevice } from './api.ts';
import { createPending } from './pending.ts';

/** As long as a phone may take to pick the request up. */
const ASK_AGAIN = 20_000;

class Host {
  /** `GET /api/health`, or null while the host does not answer. */
  health = $state<HostHealth | null>(null);
  devices = $state<PairedDevice[]>([]);
  error = $state('');
  /** Ids of devices asked to connect a moment ago. */
  asked = $state<Record<string, boolean>>({});
  #pending = createPending<PairedDevice>();
  #timers = new Map<string, ReturnType<typeof setTimeout>>();

  async refresh() {
    try {
      const [health, devices] = await Promise.all([api.health(), api.devices()]);
      this.health = health;
      this.devices = this.#pending.applyTo(devices);
    } catch {
      this.health = null;
      this.devices = [];
    }
  }

  /** Shown at once; a refusal shows with the refresh that follows. */
  setFollowSystemMute(on: boolean) {
    if (this.health) this.health.setup.followSystemMute = on;
    return this.#act(() => api.changeAudio({ followSystemMute: on }));
  }

  /** Shows the change at once; the host hears about it when a drag pauses. */
  change(id: string, changes: Record<string, unknown>) {
    this.#pending.add(id, changes);
    this.devices = this.#pending.applyTo(this.devices);
    clearTimeout(this.#timers.get(id));
    this.#timers.set(
      id,
      setTimeout(() => this.#send(id), 150)
    );
  }

  /** Asks an open app to connect; its user decides. */
  async connect(id: string) {
    this.asked[id] = true;
    setTimeout(() => delete this.asked[id], ASK_AGAIN);
    await this.#act(() => api.connectDevice(id));
  }

  disconnect(id: string) {
    return this.#act(() => api.disconnectDevice(id));
  }

  forget(id: string) {
    return this.#act(() => api.forgetDevice(id));
  }

  async #send(id: string) {
    const changes = this.#pending.get(id);
    if (!changes) return;
    await this.#act(async () => {
      try {
        await api.changeDevice(id, changes);
      } finally {
        this.#pending.settle(id, changes);
      }
    });
  }

  async #act(action: () => Promise<unknown>) {
    this.error = '';
    try {
      await action();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
    await this.refresh();
  }
}

export const host = new Host();
