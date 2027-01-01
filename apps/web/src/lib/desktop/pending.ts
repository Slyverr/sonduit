// Device changes the host has not confirmed yet. They are laid over what it reports, so a slider does
// not jump back while it is being dragged, and dropped once it answers, so a refusal shows.

export function createPending<T extends { id: string } = { id: string; [key: string]: unknown }>() {
  const pending = new Map<string, Record<string, unknown>>();
  return {
    add(id: string, changes: Record<string, unknown>) {
      pending.set(id, { ...pending.get(id), ...changes });
    },
    /** What is waiting for the host's answer for a device. */
    get(id: string) {
      return pending.get(id);
    },
    /** Forgets the changes that were sent, keeping any made to the same fields since. */
    settle(id: string, sent: Record<string, unknown>) {
      const rest = Object.entries(pending.get(id) ?? {}).filter(([key, value]) => sent[key] !== value);
      if (rest.length) pending.set(id, Object.fromEntries(rest));
      else pending.delete(id);
    },
    applyTo(devices: T[]): T[] {
      return devices.map((d) => ({ ...d, ...pending.get(d.id) }));
    },
  };
}
