fn main() {
    // The program's own icon (desktop, taskbar, Start menu) is compiled into the exe from icons/icon.ico.
    // Cargo doesn't watch that file by itself, so a new logo would never reach the exe without this.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=windows/app.manifest");

    // Tauri links its Windows resource (icon, version and manifest) into the program only, so the test
    // binary had no manifest and couldn't even load (STATUS_ENTRYPOINT_NOT_FOUND: TaskDialogIndirect needs
    // Common Controls v6). With the GNU toolchain we keep Tauri's icon and version, and link the same
    // manifest (windows/app.manifest, Tauri's own) separately into every binary: the program and the tests.
    let gnu_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    if gnu_windows
        && let Some(object) = manifest_object() {
            tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()))
                .expect("tauri build");
            println!("cargo:rustc-link-arg={}", object.display());
            return;
        }
    tauri_build::build()
}

/// Compiles windows/app.manifest into a resource object with windres. None if windres isn't there.
fn manifest_object() -> Option<std::path::PathBuf> {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").ok()?);
    let manifest = std::path::Path::new("windows").join("app.manifest").canonicalize().ok()?;
    let rc = out.join("manifest.rc");
    // 1 = the app's manifest id, 24 = RT_MANIFEST
    std::fs::write(&rc, format!("1 24 \"{}\"\n", manifest.display().to_string().replace('\\', "/"))).ok()?;
    let object = out.join("manifest.o");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".into());
    let ok = std::process::Command::new(windres).arg("-i").arg(&rc).arg("-O").arg("coff").arg("-o").arg(&object).status().ok()?.success();
    ok.then_some(object)
}
