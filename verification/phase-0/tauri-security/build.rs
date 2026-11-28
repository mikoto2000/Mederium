fn main() {
    // Disposable 1px resource icon, generated only inside Cargo OUT_DIR.
    let icon = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("probe.ico");
    let mut bytes = vec![
        0, 0, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 32, 0, 48, 0, 0, 0, 22, 0, 0, 0,
    ];
    bytes.extend_from_slice(&[40, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0]);
    bytes.extend_from_slice(&[0; 24]);
    bytes.extend_from_slice(&[0x80, 0x80, 0x80, 0xff, 0, 0, 0, 0]);
    std::fs::write(&icon, bytes).unwrap();
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new().window_icon_path(icon))
            .app_manifest(tauri_build::AppManifest::new().commands(&[
                "status",
                "report",
                "forbidden",
            ])),
    )
    .expect("probe configuration");
}
