//! Embeds the application icon, version info, and the application manifest
//! (Common Controls v6 + DPI awareness) into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=main.ico");
    println!("cargo:rerun-if-changed=app.manifest");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("main.ico");
    res.set_manifest_file("app.manifest");
    res.set("ProductName", "BitLocker Helper");
    res.set("FileDescription", "BitLocker Helper");
    res.set("LegalCopyright", "MIT");

    // A missing resource compiler should not make the app unbuildable,
    // but it must be loud enough to notice.
    if let Err(err) = res.compile() {
        println!("cargo:warning=could not embed Windows resources: {err}");
    }
}
