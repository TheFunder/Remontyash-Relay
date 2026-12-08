fn main() {
    // Require UAC elevation only for the shipping release binary. Debug and
    // test builds stay asInvoker so `cargo test --workspace` can execute them.
    let release = std::env::var("PROFILE")
        .map(|profile| profile.eq_ignore_ascii_case("release"))
        .unwrap_or(false);

    let windows = if release {
        tauri_build::WindowsAttributes::new()
            .window_icon_path("icons/icon.ico")
            .app_manifest(include_str!("windows-app-manifest.xml"))
    } else {
        tauri_build::WindowsAttributes::new().window_icon_path("icons/icon.ico")
    };

    tauri_build::try_build(
        tauri_build::Attributes::new().windows_attributes(windows),
    )
    .expect("failed to run tauri-build");
}
