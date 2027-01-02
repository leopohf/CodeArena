//! Puts the icon in the Windows executable: GPUI shows it in the window.

fn main() {
    println!("cargo:rerun-if-changed=windows/app.rc");
    #[cfg(windows)]
    embed_resource::compile("windows/app.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("embed the icon");
}
