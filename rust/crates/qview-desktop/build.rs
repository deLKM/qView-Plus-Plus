fn main() {
    println!("cargo:rerun-if-changed=../../../assets/qview.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("../../../assets/qview.ico");
        winresource::WindowsResource::new()
            .set_icon(icon.to_str().expect("Icon path must be UTF-8"))
            .set("FileDescription", "qView++ image viewer")
            .set("ProductName", "qView++")
            .set("OriginalFilename", "qview-plus-plus.exe")
            .set("LegalCopyright", "qView++ and qView contributors; GPL-3.0")
            .compile()
            .expect("Could not compile Windows application resources");
    }
}
