// Compiles the disposable bridge TU with MSVC (the target toolchain, and MSVC-ABI compatible with
// the clang-cl-built archive). The archive itself is NOT added here: the locked v8 crate already
// emits rustc-link-lib=static=rusty_v8 (+ its link-search dir), so the symbol resolves through
// that one existing dependency at final link time.

fn main() {
  println!("cargo:rerun-if-changed=src/bridge.cc");
  let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
  if target_os != "windows" {
    // The probe is Windows/MSVC only; fail loudly rather than silently probing a different ABI.
    panic!("bridge-detach probe is pinned to the MSVC target, got target_os={target_os}");
  }
  cc::Build::new()
    .cpp(true)
    .file("src/bridge.cc")
    .flag_if_supported("/std:c++17")
    .flag_if_supported("/EHsc")
    .warnings(true)
    .compile("probe_bridge_detach");
}
