/// Prepare the native app metadata and embed the Windows icon.
fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=assets/logo.png");
    tauri_build::build();
}
