use sonduit_link::quality::budget::*;

#[test]
fn speaker_budget_sums_its_legs() {
  let b = speaker_budget(11_000, 2_500, 8_000, 14_000);
  assert_eq!(b.total_us(), 35_500);
  assert_eq!(b.get("network"), Some(2_500));
  assert_eq!(b.get("nope"), None);
}

#[test]
fn mic_budget_has_the_packetizing_leg() {
  let b = mic_budget(12_000, 5_000, 2_500, 12_000, 25_000);
  assert_eq!(b.total_us(), 56_500);
  assert_eq!(b.legs.len(), 5);
  assert_eq!(b.get("packetize"), Some(5_000));
}

#[test]
fn total_saturates_instead_of_wrapping() {
  let b = speaker_budget(u32::MAX, 1, 1, 1);
  assert_eq!(b.total_us(), u32::MAX);
}
