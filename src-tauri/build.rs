fn main() {
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=windows/app.manifest");

    let manifest_dir = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is unavailable"),
    );
    let signing_contract_path = manifest_dir
        .parent()
        .expect("src-tauri must have a repository parent")
        .join("gamebar-widget")
        .join("signing-contract.json");
    println!("cargo:rerun-if-changed={}", signing_contract_path.display());
    let signing_contract_text = std::fs::read_to_string(&signing_contract_path)
        .expect("failed to read gamebar-widget/signing-contract.json");
    let signing_contract: serde_json::Value =
        serde_json::from_str(signing_contract_text.trim_start_matches('\u{feff}'))
            .expect("invalid gamebar-widget/signing-contract.json");
    let widget_thumbprint = signing_contract["certificateThumbprint"]
        .as_str()
        .expect("signing contract is missing certificateThumbprint");
    println!("cargo:rustc-env=CSMATCHHUD_WIDGET_CERT_THUMBPRINT={widget_thumbprint}");

    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows/app.manifest"));

    let attrs = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attrs).expect("failed to run build script");
}
