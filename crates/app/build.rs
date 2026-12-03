fn main() {
    // tauri-build doesn't watch the icon, so a changed icon.ico won't re-embed
    // on its own. Re-run the build script (which recompiles the Windows icon
    // resource) whenever it changes.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::build();
}
