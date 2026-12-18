fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    // Omit local symbols and absolute object paths at link time. See the release profile.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg-bins=-Wl,-S,-x");
    }
    for f in [
        "core.m",
        "bundle.h",
        "settings.h",
        "updater.h",
        "updater.m",
        "sources.h",
        "selection.h",
        "watch.h",
        "region.h",
        "fallback.h",
        "fallback.m",
    ] {
        println!("cargo:rerun-if-changed=../native/{f}");
    }
    println!("cargo:rerun-if-changed=../vendor/MacIMEKitC");
    let mut build = cc::Build::new();
    let mut updates = false;
    for var in [
        "MACOS_APP_SPARKLE_PUBLIC_KEY",
        "TYPEPILOT_SPARKLE_PUBLIC_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
        updates |= std::env::var_os(var).is_some_and(|value| !value.is_empty());
    }
    if updates {
        let frameworks = std::path::Path::new(
            "../../../build/Sparkle.noindex/Sparkle.xcframework/macos-arm64_x86_64",
        )
        .canonicalize()
        .expect("Run python3 scripts/prepare-macos.py before building with Sparkle");
        println!("cargo:rerun-if-changed=../../../scripts/prepare-macos.py");
        println!("cargo:rustc-link-search=framework={}", frameworks.display());
        println!("cargo:rustc-link-lib=framework=Sparkle");
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        build
            .define("TP_SPARKLE", None)
            .flag(format!("-F{}", frameworks.display()))
            .file("../native/updater.m");
    }
    build
        .include("../vendor/MacIMEKitC")
        .files([
            "../native/core.m",
            "../native/fallback.m",
            "../vendor/MacIMEKitC/MacIMEKitC.c",
        ])
        .flag("-fobjc-arc")
        .flag("-Wno-deprecated-declarations")
        .compile("resident");
    for f in [
        "Cocoa",
        "Carbon",
        "ApplicationServices",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}
