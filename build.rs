fn main() {
    println!("cargo:rerun-if-changed=ui/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if let Ok(output) = std::process::Command::new(std::env::var("RUSTC").unwrap_or("rustc".into()))
        .arg("--version")
        .output()
    {
        println!(
            "cargo:rustc-env=ORBIT_RUSTC={}",
            String::from_utf8_lossy(&output.stdout).trim()
        );
    }
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        winresource::WindowsResource::new()
            .set_icon("ui/icon.ico")
            .set("ProductName", "Orbit Browser")
            .set("FileDescription", "Orbit Browser")
            .set("CompanyName", "Orbit")
            .set("InternalName", "Orbit")
            .set("OriginalFilename", "Orbit.exe")
            .set("LegalCopyright", "© Orbit Browser. Licencja MIT.")
            .compile()
            .expect("Nie można zbudować zasobów Windows");
    }
}
