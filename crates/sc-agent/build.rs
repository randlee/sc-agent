//! Wheel builds enable PyO3's extension-module feature through maturin and
//! resolve Python symbols when the interpreter loads the cdylib. These macOS
//! linker flags apply only to the cdylib; Cargo test executables link libpython.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_PYTHON").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
    {
        println!("cargo:rustc-cdylib-link-arg=-undefined");
        println!("cargo:rustc-cdylib-link-arg=dynamic_lookup");
    }
}
