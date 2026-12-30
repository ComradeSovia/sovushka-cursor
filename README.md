# Sovushka Cursor

Sovushka is a tiny 3D owl companion for Windows. She runs after your pointer, turns her back when you head north, and tumbles when you scroll. Leave her alone for a while and she curls up for a nap.

**[Download Preview 2 for Windows 11 x64](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.8.5-preview.2/Sovushka-Windows-x64.zip)** · [SHA-256](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.8.5-preview.2/Sovushka-Windows-x64.zip.sha256) · [Release notes](https://github.com/ComradeSovia/sovushka-cursor/releases/tag/v0.8.5-preview.2)

**Coming from Preview 1?** Quit the old tray app, extract the new package into its own folder and start the new executable. Your saved sizes and movement preferences carry over. [Preview 1 remains available](https://github.com/ComradeSovia/sovushka-cursor/releases/tag/v0.8.5-preview.1).

## Start here

1. Extract **Sovushka-Windows-x64.zip** and open **Sovushka.exe**. The app runs offline. It needs no installer, account or administrator privileges.
2. Left-click the owl in the notification area to open **Settings**. Check the hidden icons if needed. Opening the app again also brings up Settings.
3. For a larger companion on a high-resolution display, try a **Character height** of **139** and a **Ball diameter** of **19**. Enable **Show red ball** to give her something to chase.
4. Right-click the tray icon for **Pause**, **Resume** or **Quit**.

The Windows pointer stays visible. The optional red ball starts off. The companion uses small click-through windows and leaves your system cursor scheme untouched.

## Play

| Try this | What she does |
| --- | --- |
| Move away | Turns toward the destination and speeds up as the gap grows |
| Left-click | Slides in or blinks across the gap, then kicks with the nearer boot |
| Right-click | Taps with the nearer wing |
| Hold and drag | Hangs on and scrambles after the pointer |
| Scroll | Rolls along the ground, rests for a moment, then gets up |
| Leave the pointer still | Looks around, then lies down after 20 seconds |

## Inside Settings

Preview 2 brings the snowy landscape, paper plane and size preview to Windows. The panel follows your Windows light or dark appearance. It runs on its own thread so the desktop companion can keep moving as you edit.

- **Character height** and **Ball diameter** — Drag a slider to preview, then release to apply. You can also type a whole number and press Enter, or use the up and down arrows. Character height ranges from 32 to 320 and ball diameter from 8 to 64 logical pixels. The initial values are 48 and 14.
- **Actual size** — The scene uses the size on your display when it fits. If the scene needs to shrink, the caption shows the preview percentage. The desktop keeps your chosen size.
- **Movement** — Choose **Follow** or **Click to move**. In the latter mode, she waits at the last destination until you click again.
- **Show red ball** and **Action effects** — Control the ball and motion accents independently.
- **Make room for typing** — She steps aside in apps that expose the Windows text caret. Some custom editors and input methods keep the caret private.
- **Animation** — **Live 3D** uses the full rig. **Baked** uses pre-rendered poses in eight directions.

Select **Restore defaults** to reset the controls. **Done** and Ctrl+W close Settings. Escape discards an unfinished size edit and returns to the tray.

Settings stay in `%LOCALAPPDATA%\Sovushka\settings.ini`. To remove the app, quit from the tray and delete the extracted folder. You can also remove the settings file.

## Preview status

**0.8.5-preview.2** is an unsigned, portable x64 build. Compatibility checks ran under Wine on Apple Silicon. Native Windows 11 hardware, mixed-DPI displays, session switching and physical input remain unverified.

This repository distributes the compiled preview. Choose the **Sovushka-Windows-x64.zip** release asset for the application. GitHub's automatic source archives contain the repository documentation.

<details>
<summary>Optional local diagnostics</summary>

The executable includes an off-screen self-check. To run it manually, open PowerShell in the extracted folder.

```powershell
$p = Start-Process .\Sovushka.exe -ArgumentList '--self-test', 'check.txt' -Wait -PassThru
Get-Content .\check.txt
$p.ExitCode
```

A successful check ends with `PASS` and exit code 0. The check uses its own windows and leaves the physical pointer and saved settings alone.

The optional performance fixture uses synthetic input and writes a local CSV. Each invocation covers sleep, motion, clicks and dragging for 60 seconds each. It measures submission latency. Screen latency is outside its scope.

```powershell
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','mesh.csv','60','mesh' -Wait
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','baked.csv','60','baked' -Wait
```

</details>
