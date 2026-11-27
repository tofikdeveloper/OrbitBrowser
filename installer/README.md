# Orbit Browser installer

The Windows x64 installer is built with Inno Setup 7.1.0. It contains the browser, supports a custom destination, creates a Start menu shortcut and optionally a desktop shortcut, and registers an uninstaller for the current Windows user. Installation does not select a default browser or pin the taskbar. The gradient is drawn from actual extraction progress; no simulated download or delay is used in the release installer.

The two required Microsoft C++ runtime DLLs are copied from the Visual Studio x64 redistributable folder into the application folder. Build verification requires valid Microsoft signatures. Shared system DLLs are not overwritten. Application-local CRT updates must be shipped with subsequent Orbit versions.

The signed Microsoft WebView2 bootstrapper is included. If the shared web runtime is present it is skipped. If absent, the official bootstrapper prepares the required browser component, which needs internet access. Failure stops installation with an explanation. The shared runtime is retained during uninstall. This prerequisite path has not been exercised on a clean virtual machine; the existing-runtime path is covered by the transaction test.

Build on Windows with Rust MSVC, Visual Studio C++ tools, Node.js and Inno Setup 7:

```powershell
cargo build --release --locked
npm.cmd ci
node installer/build-assets.cjs
./installer/build.ps1 -AppExe ./target/release/Orbit.exe
```

`-Compiler` selects ISCC.exe and `-CRTRoot` selects a licensed x64 Microsoft.VC*.CRT redistributable folder. The build script downloads the bootstrapper from Microsoft's official link when it is not cached, and validates its Microsoft signature. Hashes and signer details are recorded in installer/vendor. Generated vendor binaries are excluded from the source archive and can be recreated by the build script.

For isolated installation tests:

```powershell
./installer/build.ps1 -AppExe ./target/release/Orbit.exe -TestBuild
./qa/installer17.ps1 -AppExe ./target/release/Orbit.exe
```

QA builds use a unique application ID and unique shortcuts. They never install a shared runtime. Only a QA build has a paint-only gradient preview button. The release installer has no preview button. The transaction test installs into an isolated workspace folder with spaces and Polish characters, checks the shortcuts and Windows app registration, starts Orbit with an isolated profile and verifies the actual loaded CRT paths, reinstalls, and uninstalls. Unrelated files must survive.

Uninstall never removes the browser profile directory. Browser protocol registration is removed only when its open command still points to this specific installed Orbit.exe. A later registration by a different Orbit executable is retained.
