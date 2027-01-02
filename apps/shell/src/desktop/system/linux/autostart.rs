//! "Start at login": a desktop entry in the user's autostart folder, which the session reads.

use std::fs;
use std::path::PathBuf;

use crate::desktop::variant;

/// An installed app is started by name, not path: an upgrade moves the program, and a package may
/// wrap it. An AppImage is on no path, so it is started by the file it was run from.
fn entry(appimage: Option<&str>, variant: Option<&str>) -> String {
  let program = appimage.map_or_else(|| "sonduit-app".to_string(), quoted);
  let (title, exec) = match variant {
    Some(variant) => (
      format!("Sonduit {variant}"),
      format!("env SONDUIT_VARIANT={variant} {program} --hidden"),
    ),
    None => ("Sonduit".to_string(), format!("{program} --hidden")),
  };
  format!(
    "[Desktop Entry]
Type=Application
Name={title}
Exec={exec}
Icon=sonduit
X-GNOME-Autostart-enabled=true
"
  )
}

/// A path as one argument of a desktop entry's `Exec` line. The line is unescaped twice, as a
/// string and then as a command, and `%` starts a field code.
fn quoted(path: &str) -> String {
  let mut argument = String::from("\"");
  for c in path.chars() {
    match c {
      '\\' => argument.push_str(r"\\\\"),
      '"' | '`' | '$' => {
        argument.push_str(r"\\");
        argument.push(c);
      }
      '%' => argument.push_str("%%"),
      c => argument.push(c),
    }
  }
  argument.push('"');
  argument
}

/// The AppImage this app runs from, if it does. The AppImage's launcher sets it.
fn appimage() -> Option<String> {
  std::env::var("APPIMAGE")
    .ok()
    .filter(|path| !path.is_empty())
}

fn path() -> Option<PathBuf> {
  let config = std::env::var_os("XDG_CONFIG_HOME")
    .filter(|dir| !dir.is_empty())
    .map(PathBuf::from)
    .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
  let file = match variant() {
    Some(variant) => format!(
      "autostart/dev.sonduit.app.{}.desktop",
      variant.to_lowercase().replace([' ', '-'], "_")
    ),
    None => "autostart/dev.sonduit.app.desktop".to_string(),
  };
  Some(config.join(file))
}

/// An AppImage can be moved or replaced by a newer file, so its entry follows the one last run.
pub fn follow() {
  let (Some(path), Some(appimage)) = (path(), appimage()) else {
    return;
  };
  if path.exists()
    && let Err(e) = fs::write(&path, entry(Some(&appimage), variant().as_deref()))
  {
    eprintln!("cannot change {}: {e}", path.display());
  }
}

pub fn enabled() -> bool {
  path().is_some_and(|path| path.exists())
}

pub fn set(on: bool) -> Result<(), String> {
  let path = path().ok_or("there is no home folder to write to")?;
  let written = if on {
    path
      .parent()
      .map_or(Ok(()), fs::create_dir_all)
      .and_then(|()| fs::write(&path, entry(appimage().as_deref(), variant().as_deref())))
  } else if path.exists() {
    fs::remove_file(&path)
  } else {
    Ok(())
  };
  written.map_err(|e| format!("cannot change {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn an_installed_app_is_started_by_name() {
    assert!(entry(None, None).contains("\nExec=sonduit-app --hidden\n"));
  }

  #[test]
  fn a_variant_app_keeps_its_variant() {
    let text = entry(None, Some("Next"));
    assert!(text.contains("\nName=Sonduit Next\n"));
    assert!(text.contains("\nExec=env SONDUIT_VARIANT=Next sonduit-app --hidden\n"));
  }

  #[test]
  fn an_appimage_is_started_by_its_quoted_path() {
    let entry = entry(Some("/home/a b/100%/$x.AppImage"), None);
    assert!(entry.contains(r#"Exec="/home/a b/100%%/\\$x.AppImage" --hidden"#));
  }
}
