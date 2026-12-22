fn main() {
  // WebKitGTK fails to draw on some Wayland compositors and with NVIDIA's buffers. Both settings
  // can still be overridden from the environment.
  #[cfg(target_os = "linux")]
  for (name, value) in [
    ("GDK_BACKEND", "x11"),
    ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
  ] {
    if std::env::var_os(name).is_none() {
      // Safety: nothing else is running yet that could read the environment.
      unsafe { std::env::set_var(name, value) };
    }
  }
  sonduit_app_lib::run()
}
