//! Gives Crossbar.exe its icon, its version and the information Windows shows about it.
const ABOUT: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<assemblyIdentity type="win32" name="bleper2005.Crossbar" version="1.0.0.0" processorArchitecture="amd64"/>
<description>Console style menu for your own Xbox 360 games</description>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness></windowsSettings></application>
</assembly>"#;
fn main() {
    println!("cargo:rerun-if-changed=assets/Crossbar.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/Crossbar.ico");
    r.set_manifest(ABOUT).set("ProductName", "Crossbar").set("FileDescription", "Console style menu for your own Xbox 360 games").set("CompanyName", "bleper2005").set("LegalCopyright", "Copyright (c) 2026 bleper2005, MIT license").set("OriginalFilename", "Crossbar.exe").set("InternalName", "Crossbar").set("Comments", "https://github.com/bleper2005/Crossbar");
    if let Err(e) = r.compile() { println!("cargo:warning=no program information: {e}"); }
}
