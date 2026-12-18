//! Manifiesto Windows: asInvoker (usuario estandar, nunca admin) y
//! PerMonitorV2 para que UIA, captura (xcap) e input (enigo) hablen
//! la misma escala DPI. Sin Privilegios elevados (requisito de seguridad).

fn main() {
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="0.1.0.0" processorArchitecture="amd64"
    name="sky-rs.desktop" type="win32"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    </windowsSettings>
  </application>
</assembly>
"#;
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sky-rs.manifest");
    if let Err(e) = std::fs::write(&out, manifest) {
        eprintln!("no se pudo escribir el manifiesto: {e}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
