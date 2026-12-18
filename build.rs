// Embeds the app icon into the Windows executable (no-op on every other host).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon/icon.ico");
        res.set("ProductName", "Dots & Boxes");
        res.set("FileDescription", "Dots & Boxes");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
