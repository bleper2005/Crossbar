//! Gives Crossbar.exe its icon and its version.
fn main() {
    println!("cargo:rerun-if-changed=assets/Crossbar.ico");
    let mut r = winresource::WindowsResource::new(); r.set_icon("assets/Crossbar.ico").set("ProductName", "Crossbar").set("FileDescription", "Crossbar");
    if let Err(e) = r.compile() { println!("cargo:warning=no icon: {e}"); }
}
