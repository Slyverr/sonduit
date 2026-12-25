{ inputs, ... }: {
  perSystem = { pkgs, system, ... }:
    let
      # The Android SDK is unfree and needs its license accepted, so it gets its own nixpkgs.
      androidPkgs = import inputs.nixpkgs {
        inherit system;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };
      ndkVersion = "27.0.12077973";
      buildToolsVersion = "36.0.0";
      androidSdk = (androidPkgs.androidenv.composeAndroidPackages {
        buildToolsVersions = [ buildToolsVersion ];
        platformVersions = [ "36" ];
        includeNDK = true;
        ndkVersions = [ ndkVersion ];
      }).androidsdk;
    in
    {
      devShells.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          rust-analyzer
          bun
          # The host links against PipeWire and drives it with its tools.
          pkg-config
          rustPlatform.bindgenHook
          pipewire
          playerctl
        ];

        RUST_SRC_PATH = "${pkgs.rust.packages.stable.rustPlatform.rustLibSrc}";
      };

      # For the desktop app, and the host it starts: `nix develop .#desktop`.
      devShells.desktop = pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          cargo-tauri
          bun
          pkg-config
          rustPlatform.bindgenHook
          pipewire
          playerctl
        ];
        buildInputs = with pkgs; [
          webkitgtk_4_1
          gtk3
          libsoup_3
          librsvg
          openssl
          libayatana-appindicator
          glib-networking
        ];
        # The tray library is loaded at run time, not linked.
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.libayatana-appindicator ];
        # TLS for the web view, which the update check needs; a package's wrapper sets this itself.
        GIO_EXTRA_MODULES = "${pkgs.glib-networking}/lib/gio/modules";
      };

      # For the phone app: `nix develop .#android`.
      devShells.android = androidPkgs.mkShell {
        packages = with androidPkgs; [
          # rustup rather than nixpkgs' Rust: it provides the Android targets' standard libraries.
          rustup
          cargo-tauri
          bun
          jdk17
          androidSdk
        ];

        shellHook = ''
          export ANDROID_HOME="${androidSdk}/libexec/android-sdk"
          export NDK_HOME="$ANDROID_HOME/ndk/${ndkVersion}"
          # Override what an installed Android Studio or a CI runner may have set.
          export ANDROID_SDK_ROOT="$ANDROID_HOME" ANDROID_NDK_ROOT="$NDK_HOME" ANDROID_NDK_HOME="$NDK_HOME"
          export JAVA_HOME="${androidPkgs.jdk17}"
          # Gradle's downloaded aapt2 is a generic Linux binary, which does not run on NixOS.
          export GRADLE_OPTS="-Dorg.gradle.project.android.aapt2FromMavenOverride=$ANDROID_HOME/build-tools/${buildToolsVersion}/aapt2"
          export PATH="$ANDROID_HOME/platform-tools:$PATH"
          # The NDK's compilers, so plain `cargo clippy --target aarch64-linux-android` works.
          ndk_bin="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
          export CC_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang"
          export CXX_aarch64_linux_android="$ndk_bin/aarch64-linux-android24-clang++"
          export AR_aarch64_linux_android="$ndk_bin/llvm-ar"
          export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
          rustup show active-toolchain >/dev/null 2>&1 || rustup default stable
          rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
        '';
      };
    };
}
