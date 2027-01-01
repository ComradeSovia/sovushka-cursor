# Sovushka Cursor for Windows 10 and 11

Run `Sovushka-Setup-x64.exe` to install for your account. The installer adds Sovushka Cursor to Start and to the installed apps list. It uses `%LOCALAPPDATA%\Programs\Sovushka Cursor`. No administrator access is required. This installer is unsigned.

For portable use, extract the entire `Sovushka-Windows-x64.zip` archive into a permanent folder and open `Sovushka.exe`. Use only one copy. If you move a portable copy, turn off startup before moving it.

## Using the tray

Move the mouse to lead the owl. The standard build keeps your Windows pointer visible. Mouse clicks reach the app underneath. **Show red ball** adds a marker. **Test** in Settings previews movement, clicks, dragging and scrolling.

Find the monochrome owl in the notification area, including hidden icons. Left-click for **Settings** or right-click for the menu. Closing Settings leaves Sovushka running in the tray. Launching the app again opens Settings. **Pause** temporarily hides the overlay and **Quit** exits.

- **Start at sign-in** adds a shortcut in your Windows Startup folder. Turn it off to remove the shortcut. Windows may also control the shortcut in **Startup apps**.
- **Check for updates…** looks up the latest release. Choose **Update now** to verify the signed release list, download Setup and check its contents. Sovushka quits when Setup opens. Finish the wizard to update. Choose **Release page** for a portable ZIP or **Later** to skip.
- **Notify me about updates** enables a daily check while running. It is off by default. Reminders only check the version. Each download requires your approval.

Windows 10 uses the native title bar and falls back to older sizing APIs where necessary. Capture exclusion is requested only on Windows 10 version 2004 and later when presentation pause is enabled. Use **Pause** before recording when the owl must be hidden.

## Remove or check

Quit from the tray. Uninstall from **Settings → Apps**. For a portable copy, disable **Start at sign-in**, quit, then delete the extracted folder. Preferences are kept in `%LOCALAPPDATA%\Sovushka`.

For an offline check, open PowerShell in the application folder and run

```powershell
Start-Process .\Sovushka.exe -ArgumentList '--self-test', 'check.txt' -Wait
Get-Content .\check.txt
```

Look for `PASS` on the last line. The check uses its own hidden windows and leaves your physical pointer and saved settings alone. If this folder also contains `CURSOR-LAB.md`, read it before trying the experimental replacement feature.
