# Sovushka Cursor for Linux

Choose **one** package for your x86-64 computer. These packages are unsigned. They use your system's Qt and desktop libraries. Install with your distribution's software manager so it can resolve missing dependencies. No background service starts at install time.

| System | Package | Install from the download folder |
| --- | --- | --- |
| Debian 12 or 13, Ubuntu 24.04 or 26.04 LTS and compatible derivatives such as Linux Mint 22 | DEB | `sudo apt install ./sovushka-cursor_0.11.0-1_amd64.deb` |
| Fedora Workstation or KDE | RPM | `sudo dnf install ./sovushka-cursor-0.11.0-1.x86_64.rpm` |
| openSUSE Tumbleweed | RPM | `sudo zypper install ./sovushka-cursor-0.11.0-1.x86_64.rpm` |
| Arch Linux and compatible rolling distributions with current libraries | Pacman | `sudo pacman -U ./sovushka-cursor-0.11.0-1-x86_64.pkg.tar.zst` |
| SteamOS or a compatible desktop without administrator access | Portable archive | Extract `Sovushka-SteamOS-x86_64.tar.gz` and run `bash Install.sh` in that directory. |

For a managed or immutable installation, use the portable archive if your desktop already has the required libraries. Keep the system's normal package verification policy. For local builds you can compare all files with the supplied SHA-256 list before installing.

## First launch

Open **Sovushka Cursor** from the app menu. Move inside the preview, enable **Show red ball** and try **Start desktop follow**. Open the app again or use the tray to return to Settings. **Pause follow** removes the owl. **Quit** exits. To keep following after your next sign-in, choose **Options → Start at login**. You can also find this option in the tray. On desktops without a tray, relaunch the app to reopen Settings.

**Options → Check for updates…** checks the latest version. **Notify me about updates** enables a daily check while running. Both use a header-only request. Choose **Later** to skip or **Update now** to download and verify the matching package. Finish the installation in your software manager, then restart Sovushka. If an archive viewer opens, choose **Show in folder** and use the command above. Unrecognized installations offer the release page for a manual download.

- **KDE Plasma Wayland** uses a temporary KWin script to read pointer position. Pausing or quitting removes the script.
- **Hyprland** needs cursor position support (tested on 0.57.2). Choose **Start desktop follow** and move the mouse. If prompted, allow [`cursorpos`](https://wiki.hypr.land/0.57.0/configuring/core/advanced-configuration/permissions/#cursorpos) for Sovushka. The app uses position events only. It never requests screen or cursor images. If the permission dialog is missing, install `hyprland-guiutils` and restart Hyprland.
- **GNOME Wayland** uses the included **Sovushka Follow** extension. After installing the system package, sign out and back in so GNOME discovers it. Enable it in **Extensions**, or run `gnome-extensions enable sovushka@sovia.work` as your normal user. Then choose **Start desktop follow** in the active Settings window. The extension targets GNOME Shell 45–51. It has been exercised on 46, 50 and 51. It stays idle until you start Follow. To turn it off, run `gnome-extensions disable sovushka@sovia.work`. The portable archive alone does not install an extension.
- **Composited X11** supports global motion, clicks, dragging, scrolling and **Click to move**. XInput 2.1, the Shape extension and an ARGB visual are required. The owl lets clicks pass through.
- **Other Wayland desktops** and older GNOME versions can preview pointer effects inside the app. Global follow needs a supported compositor. On Wayland, desktop follow responds to movement. Mouse actions also work inside the preview.

**Full-screen preview** lets you try movement, clicks, dragging and scrolling with your configured pointer size. Press **Escape** or select **Close preview** to return. See [SteamOS and controls](STEAMOS.md) for Desktop Mode setup.

Seeing a message about KWin on Hyprland? The original 0.11.0 download supports preview only on Hyprland. Quit that copy before running a build with Hyprland support.

## Check or remove

Run `sovushka --self-test` to check both renderers offline. It should end with `PASS`. Use `sovushka --desktop` for Settings or `sovushka --preview` for full-screen mouse preview. In the portable directory use `./Sovushka` in place of `sovushka`.

Turn off **Start at login** and quit before removing the package. If you enabled the GNOME extension, turn it off first. Choose the command for your package manager.

| Manager | Remove |
| --- | --- |
| APT | `sudo apt remove sovushka-cursor` |
| DNF | `sudo dnf remove sovushka-cursor` |
| Zypper | `sudo zypper remove sovushka-cursor` |
| Pacman | `sudo pacman -R sovushka-cursor` |

For a per-user installation, run `bash Install.sh --remove` from the extracted directory. For a portable copy, remove the extracted directory. Your preferences remain in `~/.config/Sovia/Sovushka.ini` or the matching directory under `$XDG_CONFIG_HOME`.

## Build packages locally

Start with the [Linux development dependencies](STEAMOS.md#build-from-the-source-tree). Build on the oldest supported system to keep the runtime requirements low. The release builder uses Debian 12 with Qt 6.4 and GNU binutils. The packaging tools reuse one native executable. No packaging step uploads or publishes anything.

| Output | Additional tools | Build command |
| --- | --- | --- |
| Portable archive | Python 3 | `make linux` |
| DEB | dpkg-deb, readelf | `LINUX_FORMATS=deb make linux-packages` |
| RPM | rpmbuild, rpm with ELF dependency generation, readelf | `LINUX_FORMATS=rpm make linux-packages` |
| Arch Linux | makepkg, fakeroot, bsdtar, zstd, readelf | `LINUX_FORMATS=arch make linux-packages` |

Run `make linux-packages` as a regular user with all tools installed to generate all formats. For a separate Arch builder use `LINUX_FORMATS="deb rpm arch-recipe" make linux-packages`. Copy the resulting `arch-recipe` folder to Arch, enter that folder and run `makepkg` as an ordinary user. The PKGBUILD checks the local payload and uses no remote sources.

Run `make test-linux` to test input, the renderers, login shortcuts, update version validation and returning from full screen. With all four packages in the same folder, run `make verify-linux` to compare their files and check the launcher and software catalog metadata. The check uses dpkg-deb, bsdtar, desktop-file-validate and appstreamcli. The default destination is `dist/`. Set `SOVUSHKA_DIST` for a separate folder.
