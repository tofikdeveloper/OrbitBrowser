<p align="center">
  <img src="https://i.imgur.com/HPWhA6P.png" width="160" alt="Orbit Logo" />
</p>

<h1 align="center">Orbit Browser</h1>
<p align="center"><strong>Your Browser, Your Orbit</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/status-alpha-orange" alt="Alpha" />
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT" />
  <img src="https://img.shields.io/badge/Open-Source-blue" alt="OpenSource" />
</p>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#screenshots">Screenshots</a> •
  <a href="#technologies">Technologies</a> •
  <a href="#license">License</a>
</p>

---

> **Note:** This is **not** the final version. Many features may differ significantly, or may be completely changed or removed before the stable release.

**Orbit** is a clean, fast, and privacy-focused web browser built with **Rust** on top of the Chromium engine.

Unlike most browsers, Orbit is designed to stay out of your way. There are no ads, no unnecessary bloat, and no data sent to advertisers. Everything stays on your device. Rust’s focus on performance and memory safety means Orbit uses significantly less RAM while remaining smooth and responsive.

## Features

- **Built-in Adblock**  
  Block ads and trackers out of the box. No extensions required. Uses EasyList and EasyPrivacy filters.

- **Clean & Minimal Design**  
  No clutter, no dark patterns, no unnecessary features. Just a beautiful, fast, and distraction-free browser.

- **Orbit Control**  
  Limit RAM and CPU usage. Perfect for weaker machines or when you want to leave resources free for other applications.

- **Chrome Extension Support**  
  Your existing Chrome extensions work in Orbit. No need to start from scratch.

- **Tab Freezing**  
  Freeze tabs you don’t need right now. They stop using RAM and CPU completely, and you can unfreeze them instantly whenever you want.

- **Orbit Known**  
  Open the sidebar and ask one of three AI agents to summarize the current page or extract the key points — all locally and privately.

- **Connect your phone**  
  Scan a QR code with Orbit for Android to sync bookmarks and open tabs straight over your Wi-Fi, end-to-end encrypted, with no server in between.

- **New tab widgets**  
  Put a clock, the weather, your time on sites and blocked ads and trackers on the new tab page, and drag each one to the corner you like.

- **Custom look with liquid glass**  
  Choose accent and toolbar colors, tab and address bar shapes, fonts and a liquid glass effect.

- **Quick answers**  
  Type a sum, a percentage, a unit or currency conversion, or "time in Tokyo" into the address bar and see the answer right away.

- **Highlighter and volume mixer**  
  Highlight text on any page in four colours (it comes back when you return), and set a separate volume for every tab.

- **Privacy grade and achievements**  
  Every site gets a grade from A to F based on its trackers, third parties and fingerprinting. Local badges reward how you use Orbit, and Orbit Runner keeps you company when the internet is gone.

- **Link previews and reading time**  
  Hover a link to see its title, image and description. Articles show an estimated reading time in the address bar and a progress bar at the top.

- **Masked emails and lookalike warnings**  
  Sign up with a +alias of your address or a disposable inbox you can read in Orbit. Lookalike sites such as paypa1.com get a warning page, and errors, offline and certificate problems have Orbit's own pages.

- **Orbit Wrapped**  
  A weekly or monthly summary of your top sites, blocked ads and time saved, computed only on your device.

- **Tab usage, Spotify and hardware acceleration**  
  Hover a tab to see its memory and CPU use, keep Spotify in the sidebar, and turn hardware acceleration off when a shared video shows up black. Type repo.orbit to open the verified Orbit repository.

- **Native interface**  
  The toolbar, tabs, menus, address suggestions, history, bookmarks, downloads, settings, Orbit Known and error pages are drawn natively with Direct2D. The web interface sleeps with a low memory target and wakes only when it is needed.

- **Privacy First**  
  No telemetry. No data sent to advertisers. Your browsing stays yours.

## Technologies

- **Rust** — Core browser logic, performance, and memory safety
- **Chromium** — Web engine and rendering

## Screenshots

| New Tab | Privacy & Data | Appearance |
|:-------:|:--------------:|:----------:|
| ![New Tab](screenshots/new-tab.png) | ![Privacy](screenshots/privacy.png) | ![Appearance](screenshots/appearance.png) |

| Orbit Control | Orbit Protection |
|:-------------:|:----------------:|
| ![Orbit Control](screenshots/control.png) | ![Protection](screenshots/protection.png) |


## Installation

Download from releases, the newest update. The installer (`Orbit-Browser-<version>-Setup.exe`) lets you pick the language, installs Orbit for the current user without administrator rights and updates an existing installation in place. Uninstalling keeps your profile (bookmarks, history, settings).

## Building from source

Orbit is a Rust application that uses the system Microsoft Edge WebView2 runtime (Windows 10/11 x64). The interface lives in [`ui/`](ui) and is embedded in the executable.

```powershell
cargo build --release          # target/release/Orbit.exe
cargo test --release           # unit tests
npm ci                         # end-to-end tests (Playwright over WebView2)
node qa/features24.cjs         # one suite; all suites: bash qa/runall.sh
```

Installer (Inno Setup 7, Visual Studio C++ tools for the runtime DLLs):

```powershell
./installer/build.ps1 -AppExe ./target/release/Orbit.exe
```

The build script downloads the official WebView2 bootstrapper and copies the Microsoft C++ runtime DLLs, checking their Microsoft signatures; these binaries are not stored in the repository. Detailed documentation and the changelog (in Polish) are in [`docs/README.pl.md`](docs/README.pl.md).

## Contributing

Contributions are welcome! Feel free to open issues or submit pull requests.

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.

Third-party notices are available in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

---

<p align="center">
  Made with focus on performance, privacy, and simplicity.<br>
  <em>This browser is primarily created by AI, but I personally oversee the project to ensure it remains fully safe and stable.</em>
</p>
