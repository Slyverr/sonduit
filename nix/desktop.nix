# The desktop app: a window and tray icon for the host running on this computer.
{ lib, rustPlatform, callPackage, pkg-config, wrapGAppsHook3, makeDesktopItem, copyDesktopItems
, webkitgtk_4_1, gtk3, libsoup_3, librsvg, openssl, glib-networking, libayatana-appindicator
, xdg-utils, sonduit }:
let
  web = callPackage ./web.nix { };
in
rustPlatform.buildRustPackage {
  pname = "sonduit-desktop";
  version = (lib.importTOML ../apps/shell/Cargo.toml).package.version;
  src = ../.;
  cargoRoot = "apps/shell";
  buildAndTestSubdir = "apps/shell";
  cargoLock.lockFile = ../apps/shell/Cargo.lock;
  # The screens are embedded, as `cargo tauri build` does it.
  preBuild = "cp -R ${web} apps/web/dist";
  buildFeatures = [ "tauri/custom-protocol" ];
  nativeBuildInputs = [ pkg-config wrapGAppsHook3 copyDesktopItems ];
  buildInputs = [ webkitgtk_4_1 gtk3 libsoup_3 librsvg openssl glib-networking ];
  doCheck = false;
  desktopItems = [
    (makeDesktopItem {
      name = "sonduit";
      desktopName = "Sonduit";
      comment = "Use your phone as a microphone and speaker";
      exec = "sonduit-app";
      icon = "sonduit";
      categories = [ "AudioVideo" "Audio" ];
    })
  ];
  postInstall = "install -Dm644 apps/shell/icons/icon.png $out/share/icons/hicolor/512x512/apps/sonduit.png";
  # The tray library is loaded at run time, links are opened with xdg-open, and the app starts the
  # host of its own version.
  preFixup = ''
    gappsWrapperArgs+=(
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [ libayatana-appindicator ]}
      --prefix PATH : ${lib.makeBinPath [ sonduit ]}
      --suffix PATH : ${lib.makeBinPath [ xdg-utils ]}
    )
  '';
  meta = {
    description = "Sonduit desktop app";
    license = lib.licenses.gpl3Plus;
    mainProgram = "sonduit-app";
    platforms = lib.platforms.linux;
  };
}
