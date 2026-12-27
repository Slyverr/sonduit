use std::fs;

use sonduit::media::covers::Covers;
use sonduit_link::crypto::cover::CoverRef;
use sonduit_link::protocol::media::NowPlaying;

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

#[tokio::test]
async fn a_track_the_player_returns_to_without_a_cover_keeps_its_own() {
  let folder = std::env::temp_dir().join(format!("sonduit-returning-{}", std::process::id()));
  fs::create_dir_all(&folder).unwrap();
  let file = folder.join("1.png");
  fs::write(&file, b"\x89PNG\r\n\x1a\nfirst").unwrap();
  let track = |title: &str, art: String| NowPlaying {
    playing: true,
    title: title.into(),
    artist: "Artist".into(),
    player: "firefox".into(),
    art,
    ..NowPlaying::default()
  };
  let covers = Covers::default();

  let first = covers
    .of(&track("One", format!("file://{}", file.display())), None)
    .await;
  assert!(!first.is_empty());
  // Browsers delete the file when the track changes.
  fs::remove_dir_all(folder).unwrap();
  let web = "https://img.example/2".to_string();
  assert_eq!(covers.of(&track("Two", web.clone()), None).await, web);

  assert_eq!(covers.of(&track("One", String::new()), None).await, first);
  let reference = CoverRef::from_art(&first).expect("a reference");
  assert!(covers.sealed(&reference.token).is_some(), "still served");
  // A track never seen with a cover does not get another's.
  assert_eq!(covers.of(&track("Three", String::new()), None).await, "");
}

#[tokio::test]
async fn a_picture_from_the_system_is_offered_sealed() {
  let track = NowPlaying {
    playing: true,
    title: "One".into(),
    artist: "Artist".into(),
    player: "player".into(),
    art: String::new(),
    ..NowPlaying::default()
  };
  let picture = b"\xff\xd8\xff a cover".to_vec();
  let covers = Covers::default();

  let art = covers.of(&track, Some(picture.clone())).await;
  let reference = CoverRef::from_art(&art).expect("a reference");
  let sealed = covers.sealed(&reference.token).expect("the current cover");
  assert_eq!(reference.open(&sealed), Some(picture.clone()));
  // Asked every second: the same picture keeps its reference.
  assert_eq!(covers.of(&track, Some(picture)).await, art);

  let other = NowPlaying {
    title: "Two".into(),
    ..track
  };
  assert_eq!(covers.of(&other, Some(b"not a picture".to_vec())).await, "");
}

#[tokio::test]
async fn the_users_picture_outlasts_the_covers_and_follows_its_file() {
  let folder = std::env::temp_dir().join(format!("sonduit-account-{}", std::process::id()));
  fs::create_dir_all(&folder).unwrap();
  let files = ["missing", "notes", "face"].map(|name| folder.join(name));
  let face = b"\x89PNG\r\n\x1a\na face";
  fs::write(&files[1], b"not a picture").unwrap();
  fs::write(&files[2], face).unwrap();
  let covers = Covers::default();

  let art = covers.account(&files).await;
  let reference = CoverRef::from_art(&art).expect("a reference");
  for number in 0..20 {
    let cover = folder.join(format!("{number}.png"));
    fs::write(&cover, b"\x89PNG\r\n\x1a\na cover").unwrap();
    covers.publish(format!("file://{}", cover.display())).await;
  }
  let sealed = covers.sealed(&reference.token).expect("still served");
  assert_eq!(reference.open(&sealed).as_deref(), Some(&face[..]));
  assert_eq!(covers.account(&files).await, art, "not sealed again");

  fs::remove_file(&files[2]).unwrap();
  assert_eq!(covers.account(&files).await, "");
  assert!(covers.sealed(&reference.token).is_none(), "gone with it");
  fs::remove_dir_all(folder).unwrap();
}
