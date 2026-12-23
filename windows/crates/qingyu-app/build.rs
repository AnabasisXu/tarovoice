fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/qingyu.ico");
    println!("cargo:rerun-if-changed=qingyu.manifest");
    println!("cargo:rerun-if-changed=build.rs");

    // Gate on the target, not the host: building for Windows on Linux or macOS must
    // embed the icon and manifest too, otherwise Explorer shows a blank executable and
    // the app runs without its DPI/awareness manifest. `winresource` picks the
    // target-prefixed windres (`x86_64-w64-mingw32-windres`) when HOST != TARGET.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/icons/qingyu.ico");
    res.set("ProductName", "QingYu (TaroVoice)");
    res.set("FileDescription", "清语 · QingYu — TaroVoice Input for Windows");
    res.set("CompanyName", "TaroBird / cloveric");
    res.set("LegalCopyright", "Copyright 2026 cloveric · Apache-2.0");
    res.set("InternalName", "QingYu");
    res.set("OriginalFilename", "QingYu.exe");
    res.set_manifest_file("qingyu.manifest");
    if let Err(err) = res.compile() {
        panic!("failed to compile Windows resources: {err}");
    }
}
