# Install Sovushka

Pick your system on the [download page](https://github.com/ComradeSovia/sovushka-cursor/releases/latest). If you already have the owl, quit it before a manual install.

| Device | First launch |
| --- | --- |
| Mac | Run the PKG on macOS 12 or later. Open **Applications → Sovushka** once. Click the owl in the menu bar for Settings. The same package works on Intel and Apple silicon. |
| Windows 10 or 11 x64 | Run Setup and start Sovushka. Look for the owl in the system tray or under **Show hidden icons**. [Windows help](../apps/windows/WINDOWS.md) |
| Linux x86-64 | Install the [package for your distribution](../apps/linux/LINUX.md). Open **Sovushka Cursor → Start desktop follow**. See [Wayland setup](../apps/linux/LINUX.md#first-launch) for GNOME and Hyprland. |
| SteamOS | In Desktop Mode, extract the archive. Open that folder in Konsole and run `bash Install.sh`. [SteamOS help](../apps/linux/STEAMOS.md) |
| Chrome or Edge | Extract the ZIP to a folder you can keep. Open **Extensions → Manage extensions**, turn on **Developer mode**, then **Load unpacked**. Select the folder containing `manifest.json`. Refresh an ordinary web page. |

The Mac app is ad hoc signed and has no Apple notarization. The installers and Linux packages are unsigned. Your system may warn or block installation. Keep your system protections enabled. [File checksums](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.11.1/SHA256SUMS.txt)

## Portable downloads

- [Mac ZIP](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.11.1/Sovushka-macOS.zip) · Extract and move `Sovushka.app` to Applications.
- [Windows ZIP](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.11.1/Sovushka-Windows-x64.zip) · Choose **Extract All** and open `Sovushka.exe`. Keep the whole folder together.
- [Linux archive](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.11.1/Sovushka-SteamOS-x86_64.tar.gz) · Extract and run `./Sovushka` on a [compatible desktop](../apps/linux/STEAMOS.md#compatibility-and-checks).

## Everyday use

Move the pointer, click, drag or scroll. Clicks still reach the window underneath. Choose **Pause** to hide the owl or **Quit** to stop. Closing Settings leaves the owl running.

Login startup is off by default. Choose **Open at Login** on Mac, **Start at sign-in** on Windows or **Options → Start at login** on Linux.

## Updates

On 0.10.0 or earlier, install the latest version manually. On 0.11.0 or later, choose **Check for Updates** from the owl menu or Linux **Options**. Optional daily reminders are off by default. **Later** skips the download.

**Update Now** verifies the signed release list, downloads your installer, then checks its size and SHA-256. If a check fails, the update stops. The signature covers the update list and is separate from system publisher signing.

- **Mac and Windows** open the system installer or Setup. Finish there and reopen Sovushka.
- **Linux** opens your software manager. If an archive viewer opens, choose **Show in folder** and follow the [package instructions](../apps/linux/LINUX.md).
- **SteamOS** installations made with `Install.sh` test the new copy, replace the local program and restart it.
- **Portable copies and browser extensions** use manual downloads. To keep Windows portable, choose **Release page**. For the extension, replace the unpacked files and click **Reload** in the extensions manager.

## Privacy

Pointer animation runs locally. On Mac, typing activity helps the owl move aside. Optional Accessibility access lets it locate the caret. Sovushka does not log typed text. The extension stores preferences and muted sites locally.

Desktop version checks request the headers of the [latest release](https://github.com/ComradeSovia/sovushka-cursor/releases/latest). GitHub receives ordinary connection information, including your IP address. Update requests contain no pointer activity, typed text or settings.
