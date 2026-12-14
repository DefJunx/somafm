//! Embeds the app icon into the Windows executable. GPUI loads the window and taskbar icon
//! from icon resource 1 of the running module, so without this the window has no icon.
fn main() {
    println!("cargo:rerun-if-changed=../icons/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("../icons/icon.ico", "1");
        res.compile().expect("embed Windows icon resource");
    }
}
