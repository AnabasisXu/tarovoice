fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/qingyu.ico");
    println!("cargo:rerun-if-changed=qingyu.manifest");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    {
        // Only invoke rc.exe when compiling natively on Windows.
        // Cross-host `cargo check --target x86_64-pc-windows-msvc` from macOS/Linux skips resource linking.
        if std::env::consts::OS == "windows" {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/icons/qingyu.ico");
            res.set("ProductName", "QingYu (TaroBird Voice)");
            res.set("FileDescription", "清语 · QingYu — TaroBird Voice Input for Windows");
            res.set("CompanyName", "TaroBird / cloveric");
            res.set("LegalCopyright", "Copyright 2026 cloveric · Apache-2.0");
            res.set("InternalName", "QingYu");
            res.set("OriginalFilename", "QingYu.exe");
            res.set_manifest_file("qingyu.manifest");
            if let Err(err) = res.compile() {
                panic!("failed to compile Windows resources: {err}");
            }
        }
    }
}
