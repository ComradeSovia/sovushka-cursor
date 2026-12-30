# Sovushka Cursor

Sovushka is a tiny 3D owl companion for Windows. She runs after your pointer, turns her back when you head north, and tumbles when you scroll. Leave her alone for a while and she curls up for a nap.

**[Download the Windows 11 x64 preview](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.8.5-preview.1/Sovushka-Windows-x64.zip)** · [SHA-256](https://github.com/ComradeSovia/sovushka-cursor/releases/download/v0.8.5-preview.1/Sovushka-Windows-x64.zip.sha256) · [Release notes](https://github.com/ComradeSovia/sovushka-cursor/releases/tag/v0.8.5-preview.1)

## Start here

1. Extract **Sovushka-Windows-x64.zip** and open **Sovushka.exe**. The app runs offline. It needs no installer, account or administrator privileges.
2. Left-click the owl in the notification area to open **Settings**. Check the hidden icons if needed. Opening the app again also brings up Settings.
3. For a larger companion on a high-resolution display, try a **Character height** of **139** and a **Ball diameter** of **19**. Enable **Show the red ball at the pointer** to give her something to chase.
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

## Make it yours

- **Size** — Set her height from 32 to 320 and the ball diameter from 8 to 64 logical pixels. The initial sizes are 48 and 14.
- **Click to move** — Let her wait at the last destination until you click again.
- **Use baked frames** — Switch from live skeletal animation to a simpler eight-direction animation.
- **Make room for the text caret** — Let her step aside when the foreground app exposes a Windows caret. Some custom editors and input methods do not provide one.

Settings stay in `%LOCALAPPDATA%\Sovushka\settings.ini`. To remove the app, quit from the tray and delete the extracted folder. You can also remove the settings file.

## Preview status

**0.8.5-preview.1** is an unsigned, portable x64 build. Compatibility checks ran under Wine on Apple Silicon. Native Windows 11 hardware, mixed-DPI displays, session switching and physical input remain unverified.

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
