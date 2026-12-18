fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    // Omit local symbols and absolute object paths at link time. See the release profile.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg-bins=-Wl,-S,-x");
    }
    println!("cargo:rerun-if-changed=../native/panel.m");
    println!("cargo:rerun-if-changed=../native/bundle.h");
    println!("cargo:rerun-if-changed=../native/settings.h");
    println!("cargo:rerun-if-changed=../native/sources.h");
    println!("cargo:rerun-if-changed=../native/watch.h");
    cc::Build::new()
        .file("../native/panel.m")
        .flag("-fobjc-arc")
        .flag("-Wno-deprecated-declarations")
        .compile("panel");
    println!("cargo:rustc-link-lib=framework=Cocoa");
    println!("cargo:rustc-link-lib=framework=Carbon");
    println!("cargo:rustc-link-lib=framework=ServiceManagement");
    println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
}
