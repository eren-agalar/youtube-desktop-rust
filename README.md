# YouTube Desktop for Windows

An independent Windows client built with Rust and WebView2. It opens the YouTube home page directly, without a separate launcher. Closing the window with **X** minimizes it to the taskbar so playback can continue.

**[Download the Windows x64 installer](https://github.com/eren-agalar/youtube-desktop-rust/releases/latest/download/YouTube-Setup-1.0.0-x64.exe)** · [Portable ZIP](https://github.com/eren-agalar/youtube-desktop-rust/releases/latest/download/YouTube-Portable-1.0.0-x64.zip) · [Release notes and checksums](https://github.com/eren-agalar/youtube-desktop-rust/releases/latest)

This community project is independent of Google and YouTube. YouTube and its trademarks belong to their respective owners.

## Install

Windows 10 or 11 x64 and an internet connection are required. Run **YouTube-Setup-1.0.0-x64.exe** and follow the English setup wizard. It installs for the current user, adds a Start menu entry and offers an optional desktop shortcut. The app does not start automatically with Windows.

Setup checks for the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). If it is missing, the bundled Microsoft bootstrapper downloads and installs it. The portable version requires WebView2 to be installed separately. Extract the ZIP to a writable folder before launching **YouTube.exe**.

The app and installer are unsigned. To verify a download, run `Get-FileHash .\YouTube-Setup-1.0.0-x64.exe -Algorithm SHA256` in PowerShell and compare the result with **SHA256SUMS.txt** on the release page.

## Using the app

| Action | Result |
| --- | --- |
| Click **X** or minimize | Keeps the player open in the taskbar. Paused videos stay paused. |
| Click the taskbar icon | Restores the same window. |
| Press **F11** | Toggles full screen. |
| Right-click the title bar or press **Alt+Space** | Opens the window menu with navigation, playback and memory controls. |
| Choose **Compact player** | Opens a supported video without comments or recommendations. Use **Open on YouTube** to return to the watch page. |
| Choose **Sleep and minimize** | Stops playback and releases the web view. Restoring the window reopens the last page. |
| Press **Alt+F4** or choose **Exit** | Quits the app completely. |

The app requests the English YouTube interface. Account preferences, video titles, ads and Windows-provided dialogs can still use other languages. Sign-in, embedded playback and background availability depend on YouTube. Switching views may reset playback position during live streams or ads.

**Memory saver** is on by default. It requests software rendering and asks WebView2 to reduce memory use after the compact player starts. If high-resolution video stutters, turn it off in the window menu. Changing the setting reloads the page. Memory use varies with the page, resolution and runtime version.

## Privacy and removal

Session cookies and cache are stored in **YouTubeData** next to the executable. Keep this folder private. The app does not import a browser profile. Top-level navigation is limited to YouTube, YouTube Music and related Google sign-in and consent pages.

To uninstall, quit with **Alt+F4**, then select **YouTube Desktop (Unofficial)** in Windows Settings under **Apps**. Uninstalling leaves the local profile in place. To clear your session, remove only the **YouTubeData** folder after closing the app.

## Build from source

Use a Windows x64 system with stable Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Building the installer also requires Inno Setup 6.3 or later and PowerShell.

```powershell
cargo fmt --check
cargo test --locked --release
cargo clippy --locked --release --no-deps -- -D warnings
cargo build --locked --release
.\packaging\build.ps1
```

The executable is written to `target\release\youtube.exe`. The packaging script verifies the Microsoft bootstrapper's signature before bundling it. It writes the installer, portable archive and checksums to `dist`. If Inno Setup is installed in a custom directory, pass `-Compiler` with the path to `ISCC.exe`.

See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependency credits.
