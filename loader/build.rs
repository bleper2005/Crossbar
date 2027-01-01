//! Gives x360iso.exe its version and the information Windows shows about it.
const ABOUT: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<assemblyIdentity type="win32" name="bleper2005.x360iso" version="1.0.0.0" processorArchitecture="amd64"/>
<description>Turns Xbox 360 disc installs into checked ISO files</description>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
</assembly>"#;
fn main() {
    let mut r = winresource::WindowsResource::new();
    r.set_manifest(ABOUT).set("ProductName", "Crossbar Loader").set("FileDescription", "Turns Xbox 360 disc installs into checked ISO files").set("CompanyName", "bleper2005").set("LegalCopyright", "Copyright (c) 2026 bleper2005, MIT license").set("OriginalFilename", "x360iso.exe").set("InternalName", "x360iso").set("Comments", "https://github.com/bleper2005/Crossbar");
    if let Err(e) = r.compile() { println!("cargo:warning=no program information: {e}"); }
}
