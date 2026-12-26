/// What Windows reads in the program about it, before it runs. The first part is Tauri's own. The second says that ATLAS is
/// made for Windows 10 and 11: a program that does not say so gets no layered windows inside its own, and `row.rs` lays one
/// over the key that enlarges the window.
const WINDOWS_MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" />
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    let windows = tauri_build::WindowsAttributes::new().app_manifest(WINDOWS_MANIFEST);
    if let Err(why) = tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)) {
        println!("{why:#}");
        std::process::exit(1);
    }
}
