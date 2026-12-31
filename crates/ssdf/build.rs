#[expect(
  clippy::disallowed_macros,
  reason = "Cargo requires these two constant build directives"
)]
fn main() {
  println!("cargo::rerun-if-changed=build.rs");
  // Unoptimized WASM can hold 16 formula frames in each of 17
  // documents while compiling a regex. Match the native test stack
  // so evaluation reaches its own depth check instead of trapping.
  if std::env::var("TARGET").as_deref()
    == Ok("wasm32-unknown-unknown")
    && std::env::var("OPT_LEVEL").as_deref() == Ok("0")
  {
    println!(
      "cargo::rustc-link-arg-cdylib=-zstack-size=2097152"
    );
  }
}
