use std::fs;

use sonduit::media::covers::Covers;
use sonduit_link::crypto::cover::CoverRef;

#[tokio::test]
async fn a_local_picture_is_offered_sealed_and_nothing_else_is() {
  let folder = std::env::temp_dir().join(format!("sonduit-covers-{}", std::process::id()));
  fs::create_dir_all(&folder).unwrap();
  let picture = b"\x89PNG\r\n\x1a\nnot much of a picture";
  fs::write(folder.join("my cover.png"), picture).unwrap();
  fs::write(folder.join("key.pem"), b"-----BEGIN PRIVATE KEY-----").unwrap();
  let at = |name: &str| format!("file://{}/{name}", folder.display());
  let covers = Covers::default();

  let art = covers.publish(at("my%20cover.png")).await;
  let reference = CoverRef::from_art(&art).expect("a reference");
  let sealed = covers.sealed(&reference.token).expect("the current cover");
  assert!(!sealed.windows(7).any(|w| w == b"picture"));
  assert_eq!(reference.open(&sealed).as_deref(), Some(&picture[..]));
  // The same file keeps its reference, so phones do not fetch it again.
  assert_eq!(covers.publish(at("my%20cover.png")).await, art);

  assert_eq!(covers.publish(at("key.pem")).await, "");
  assert_eq!(covers.publish(at("missing.png")).await, "");
  assert_eq!(covers.publish("data:image/png;base64,AA".into()).await, "");
  let web = "https://img.example/1".to_string();
  assert_eq!(covers.publish(web.clone()).await, web);
  fs::remove_dir_all(folder).unwrap();
}
