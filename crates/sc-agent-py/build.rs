//! A Python extension module resolves the interpreter's symbols when Python
//! loads it. macOS's linker rejects those undefined symbols unless told to
//! leave them for the loader, so plain `cargo build` of the cdylib fails there.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-undefined");
        println!("cargo:rustc-cdylib-link-arg=dynamic_lookup");
    }
}
