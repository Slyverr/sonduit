/**
 * Which dialog or sheet is open. `pairCode` is what a scanned pairing link carried; `forget` is the
 * device waiting to be forgotten, as `{ name, run }`, and `rename` the one being renamed, as
 * `{ name, run }` where `run` takes the new name. `picture` is the same for a device's picture, as
 * `{ picture, run }`.
 */
export const ui = $state({
  support: false,
  pairSheet: false,
  pairCode: null,
  forget: null,
  rename: null,
  picture: null,
});
