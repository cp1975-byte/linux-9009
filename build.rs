// SPDX-License-Identifier: GPL-3.0-or-later
// LINUX-9009, an analogue-style drum machine. Copyright (C) 2026 cp1975-byte and contributors.

fn main() {
    // Lets the linker find the installed X11/OpenGL libraries through the shims in sysdeps/lib.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sysdeps").join("lib");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
    windows_icon();
}

/// The stand-alone app's icon inside the .exe, with MinGW's resource compiler.
fn windows_icon() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target != "x86_64-pc-windows-gnu" {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icon.o");
    println!("cargo:rerun-if-changed=packaging/app.rc");
    println!("cargo:rerun-if-changed=packaging/linux9009.ico");
    let done = std::process::Command::new("x86_64-w64-mingw32-windres").args(["packaging/app.rc", "-O", "coff", "-o"]).arg(&out).status();
    if done.is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    } else {
        println!("cargo:warning=windres not found: the app is built without its icon");
    }
}
