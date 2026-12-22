fn main() {
  // Oboe is C++, so Android builds need the C++ runtime linked in.
  if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
    println!("cargo:rustc-link-lib=c++_static");
    println!("cargo:rustc-link-lib=c++abi");
  }
  tauri_build::build()
}
