//! Puts the icon into the program. GPUI and the tray look for it under the number 1.

fn main() {
    println!("cargo:rerun-if-changed=windows");
    #[cfg(windows)]
    embed_resource::compile("windows/sdich.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
