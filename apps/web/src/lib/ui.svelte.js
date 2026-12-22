/**
 * Which dialog or sheet is open. `pairCode` is what a scanned pairing link carried; `forget` is the
 * device waiting to be forgotten, as `{ name, run }`.
 */
export const ui = $state({ support: false, pairSheet: false, pairCode: null, forget: null });
