<p align="center">
  <img src="media/sovushka.gif" width="864" alt="A little owl chases her red ball across the snow, kicks it and winks."><br>
  <em>I hope this little owl will always keep you company, too.</em><br>
  <sub>Comrade Sovia &nbsp;·&nbsp; <a href="https://github.com/ComradeSovia/sovushka-cursor/releases/tag/v0.10.0">Release 0.10.0</a></sub>
</p>

# Sovushka Cursor

A small mouse utility that puts an animated owl beside your pointer. Move the
mouse to lead her, show a red ball to mark the pointer, or pause her while
you present. Clicks pass through the owl to the window underneath.

## Download 0.10.0

| System | Download | Get started |
| --- | --- | --- |
| macOS 12+ · Intel and Apple silicon | [Installer](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-macOS.pkg) · [ZIP](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-macOS.zip) | Run the installer or move `Sovushka.app` to Applications. Open it once, then use the owl in the menu bar. |
| Windows 10 and 11 · x64 | [Setup](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-Setup-x64.exe) · [Portable ZIP](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-Windows-x64.zip) | Install for your account or extract the ZIP. Open Sovushka and look for the owl in the notification area. [Windows guide](apps/windows/WINDOWS.md) |
| Debian, Ubuntu and Mint · x86-64 | [DEB](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/sovushka-cursor_0.10.0-1_amd64.deb) | Install with APT. See the [Linux guide](apps/linux/LINUX.md) for versions and commands. |
| Fedora and openSUSE Tumbleweed · x86-64 | [RPM](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/sovushka-cursor-0.10.0-1.x86_64.rpm) | Install with DNF or Zypper. |
| Arch Linux · x86-64 | [Pacman package](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/sovushka-cursor-0.10.0-1-x86_64.pkg.tar.zst) | Install the downloaded package with `pacman -U`. |
| SteamOS Desktop Mode · x86-64 | [Archive](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-SteamOS-x86_64.tar.gz) | Extract it and run `bash Install.sh` in that folder. [SteamOS guide](apps/linux/STEAMOS.md) |
| Chrome and Edge | [Extension ZIP](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-browser.zip) | Extract it, enable Developer mode in Extensions and choose **Load unpacked**. Select the folder containing `manifest.json`. |

[SHA-256 checksums](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/SHA256SUMS.txt) · [Source archive](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.10.0/Sovushka-source.zip) · [All releases](https://github.com/ComradeSovia/sovushka-cursor/releases)

The Mac app is ad-hoc signed. The installer is unsigned and the app has no
Apple notarization. Windows and Linux packages are unsigned. Your system may
show a warning or block installation. Check the source and checksums before
installing and keep your system's security policy in place.

## Everyday use

Open Settings from the menu bar on Mac or the tray on Windows. The owl uses a
monochrome system icon. Closing Settings leaves Sovushka running. Choose
**Quit** to exit. To launch at sign-in, enable **Open at Login** on macOS,
**Start at sign-in** on Windows or **Options → Start at login** on Linux.
Startup is off by default.

On Linux, open **Sovushka Cursor** from the app menu and select **Start desktop
follow**. KDE Wayland uses a temporary KWin script. GNOME Wayland needs the
**Sovushka Follow** extension included in the system packages. Composited X11
also supports global clicks, drags and scrolling. Other Wayland desktops can
use the preview inside the app.

## Privacy and updates

The desktop apps process pointer movement locally. On Mac, Sovushka uses
typing activity to move out of the way. With Accessibility access, it can also
locate the insertion point. It does not record what you type. The browser
extension runs on HTTP and HTTPS pages. It saves preferences and any sites
you silence in local extension storage.

Choose **Check for Updates** for a one-time check, or turn on **Notify me
about updates** to check daily while running. The desktop apps request the
headers of the [latest GitHub release](https://github.com/ComradeSovia/sovushka-cursor/releases/latest).
GitHub receives ordinary connection information including the IP address.
Sovushka sends no pointer activity, typed text or settings. In 0.10.0,
the prompt opens the download page only if you choose to visit it. Quit the
app and install the new version yourself.

## Build from source

Use stable Rust, Python 3 and GNU Make. Packages go to `dist/`. Set
`SOVUSHKA_DIST` to choose another output directory.

| Target | Requirements and command |
| --- | --- |
| macOS | Install Xcode Command Line Tools. Run `rustup target add x86_64-apple-darwin aarch64-apple-darwin` and `make macos`. |
| Windows | Use an x64 Visual Studio developer shell with the Windows SDK and NSIS 3. Run `make windows-installer`. See the [build notes](apps/windows/BUILD.md). |
| Linux | Install the [Linux build dependencies](apps/linux/LINUX.md) and run `make test-linux`, `make linux-packages` and `make verify-linux`. For the portable archive alone, run `make steamos`. |
| Browser | Run `rustup target add wasm32-unknown-unknown` and `make browser`. |

Use `make check` for formatting and Clippy, `make test` for the Rust workspace
and `make source` for the source ZIP. The root `.gitignore` lists the exact
files included in the ZIP. Runtime assets and the animated model are included.
To repeat the optional art authoring steps from an original base mesh, set
`SOVUSHKA_BASE_MODEL` to a local GLB file or place it at `art/input/model.glb`.

<p align="center">
  <a href="https://github.com/ComradeSovia/sovushka-cursor#top"><picture>
    <source media="(max-width: 640px)" srcset="media/star-small.gif">
    <img src="media/star.gif" width="864" alt="A star for Sovushka? Sign in and click Star near the project name. On mobile, tap the star icon. It turns gold.">
  </picture></a>
</p>

<p align="center">
  <sub><a href="LICENSE">Code · MIT</a> &nbsp; <a href="art/LICENSE.md">Model · CC BY 4.0</a> &nbsp; <a href="https://github.com/ComradeSovia/sovushka-cursor/raw/refs/heads/main/art/Sovushka.glb">GLB · 39 clips</a></sub>
</p>
