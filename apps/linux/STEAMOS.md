# Sovushka Cursor on SteamOS

Sovushka is a mouse utility for the desktop. It leaves the system pointer visible and lets clicks reach the window below the owl. Use **Desktop Mode** on Steam Deck. Keep your normal mouse or trackpad configuration.

## Install for your account

1. Switch to **Desktop Mode**. Extract the entire `Sovushka-SteamOS-x86_64.tar.gz` archive under Home. Keep the executable named `Sovushka`.
2. Open the extracted folder in Konsole and run `bash Install.sh`. This checks the executable and both renderers, then creates a local application menu entry. The installer uses your home directory and needs no administrator privileges.
3. Open **Sovushka Cursor** from the application menu. Select **Start desktop follow** and move your mouse or use your trackpad.
4. To start following when you sign in, open **Options → Start at login**. You can turn it off in the same menu.

For portable use, skip installation and open `Sovushka` directly in Dolphin. If needed, use **Properties → Permissions → Is executable**. Keep the folder in place if you enable login startup. Choose one installation method per account.

## Using the pointer

**Live 3D** and **Baked** use the same animations. Choose **Show red ball** to mark the pointer. To see the effect at its configured size, choose **Full-screen preview**. Move, click, drag or scroll inside the preview. Press **Escape** or select **Close preview** to return.

Open Settings from the tray or launch Sovushka again. **Pause follow** removes the overlay. **Quit** exits the app.

**Options → Check for updates…** checks the public release version. Daily reminders are optional. If you installed with `Install.sh`, choose **Update now** to download, verify and test the new version before replacing the local program and restarting. Choose **Later** to skip. If you run directly from an extracted folder, use **Open release page** to download a fresh copy.

- **KDE Plasma Wayland** uses a click-through layer. Starting follow temporarily loads a KWin script for pointer coordinates. Pausing or quitting removes it. Desktop follow responds to movement. Mouse buttons and scrolling also work inside the preview.
- **Hyprland** follows movement across workspaces. If prompted, allow `cursorpos` for Sovushka and move the mouse. The prompt requires `hyprland-guiutils`. Clicks and scrolling animate in Preview. Reopen Sovushka to pause or quit.
- **Composited X11** supports movement, clicks, drags, wheel actions and **Click to move**. XInput 2.1, the Shape extension and an ARGB visual are required.
- **GNOME Wayland** uses the optional **Sovushka Follow** extension included in the DEB, RPM and Arch system packages. If you use GNOME, choose one of those packages for desktop follow. This per-user installer leaves GNOME extensions alone.
- **Other Wayland sessions**, including Gamescope, can use the preview. They may prevent a global overlay. Use Desktop Mode for system-wide pointer follow.

Linux does not support desktop typing avoidance, replacing the system arrow or capture exclusion. Pause before recording if you want to hide the owl.

## Remove

Quit from the tray or Settings. In the extracted folder, run `bash Install.sh --remove`. If you removed that folder, the installed script can also uninstall the app.

```sh
bash "${XDG_DATA_HOME:-$HOME/.local/share}/sovushka-cursor/Install.sh" --remove
```

The installer removes its own launcher, app files and matching login shortcut. Preferences remain in `~/.config/Sovia/Sovushka.ini` or the corresponding folder under `$XDG_CONFIG_HOME`. If you only ran the portable copy, disable **Start at login** before removing its directory.

## Compatibility and checks

This x86-64 build uses system Qt 6.4 or newer with the Widgets, DBus, Network and platform plugins, the Wayland client library and the standard X11, XInput, Xrender and Xext libraries. Its local installer uses Bash and GNU core utilities. Testing was performed in isolated Linux desktop sessions. Steam Deck hardware still needs a native check.

The offline self-test checks both renderers. It does not start a desktop overlay or read your mouse. The final line should say `PASS`.

```sh
./Sovushka --self-test
./Sovushka --desktop
./Sovushka --preview
```

## Build from the source tree

On an x64 Linux development machine, use a current Rust toolchain, Python 3, GNU Make, CMake, a C++17 compiler, pkg-config, wayland-scanner and the development packages for the libraries above. On Debian 12, use `build-essential`, `cmake`, `pkg-config`, `python3`, `qt6-base-dev`, `qt6-wayland`, `libxi-dev`, `libx11-dev`, `libxext-dev`, `libxrender-dev`, `libwayland-dev`, `libwayland-bin` and `wayland-protocols`.

```sh
make steamos
make test-linux
```

The archive goes into `dist/` or the folder selected by `SOVUSHKA_DIST`. The protocol definitions come from [wlr-protocols](https://gitlab.freedesktop.org/wlroots/wlr-protocols) and [wayland-protocols](https://gitlab.freedesktop.org/wayland/wayland-protocols/-/tree/1.39/staging). Protocol notices, code licenses and model attribution are included.
