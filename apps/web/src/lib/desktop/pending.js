// Device changes the host has not confirmed yet. They are laid over what it reports, so a slider does
// not jump back while it is being dragged, and dropped once it answers, so a refusal shows.

export function createPending() {
  const pending = new Map();
  return {
    add(id, changes) {
      pending.set(id, { ...pending.get(id), ...changes });
    },
    /** What is waiting for the host's answer for a device. */
    get(id) {
      return pending.get(id);
    },
    /** Forgets the changes that were sent, keeping any made to the same fields since. */
    settle(id, sent) {
      const rest = Object.entries(pending.get(id) ?? {}).filter(([key, value]) => sent[key] !== value);
      if (rest.length) pending.set(id, Object.fromEntries(rest));
      else pending.delete(id);
    },
    applyTo(devices) {
      return devices.map((d) => ({ ...d, ...pending.get(d.id) }));
    },
  };
}
