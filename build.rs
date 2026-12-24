fn main() {
    // Lets the linker find the installed X11/OpenGL libraries through the shims in sysdeps/lib.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sysdeps").join("lib");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
}
