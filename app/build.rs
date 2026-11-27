fn main() {
    // Only these commands exist, and only the local setup page may call them (capabilities/).
    let manifest = tauri_build::AppManifest::new().commands(&["status", "choose_folder", "start"]);
    let attrs = tauri_build::Attributes::new().app_manifest(manifest);
    if let Err(e) = tauri_build::try_build(attrs) {
        println!("cargo::error={e:#}");
    }
}
