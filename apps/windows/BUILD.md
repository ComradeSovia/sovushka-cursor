# Sovushka Cursor for Windows

Windows 10 and 11 x64 · 0.11.0

Extract `Sovushka-Windows-x64.zip`, open the extracted folder and start `Sovushka.exe`. Portable use requires no installation, administrator access or account. This build is unsigned. To build a per-user installer instead, install NSIS 3 and run `make windows-installer`. Login startup is opt-in. The system pointer theme, mouse speed and global timer settings are unchanged.

The x64 binary has been exercised under Wine with a Windows 10 22H2 profile. Windows 10 and 11 hardware, desktop composition, the sign-in screen and physical input devices still need a native pass.

For a quick offline controller check, run `cargo run --manifest-path apps/windows/Cargo.toml --release --locked --example duet -- --audit` from the project root. It tests short clicks, a circular pull, two escapes and a nudge after sleep. The test only sends events to its private simulation. It exits after all four reactions have been observed.

## First run

1. Move in a slow arc. She follows the destination, turns away when running up and settles into idle actions.
2. Find the owl in the notification area. Check the hidden icons if needed. Left-click for **Settings**. Right-click for **Settings**, **Pause** or **Resume**, and **Quit**. Launching the executable a second time requests the existing settings window.
3. Enable **Show red ball** for the interaction shown in the replay. The system arrow and special cursors remain visible. The ball starts off. Its idle tug is cosmetic. Every application still receives the original input.
4. Adjust **Character height** from 32 to 320 and **Ball diameter** from 8 to 64. The numbers are logical pixels. A fresh setup uses 48 and 14. The replay uses 139 and 19 at 200% scale. Drag to preview, then release to apply. Enter a whole number or use the up and down arrows for precise changes. The left panel shows the actual size when it fits, or the percentage used for large previews.
5. Choose **Follow** or **Click to move** in Movement. In Animation, **Live 3D** uses the complete skinned mesh and solves joint contact in real time. **Baked** uses eight pre-rendered travel directions.

The settings window stays responsive on its own thread. **Done**, Ctrl+W and the window close button close Settings. Escape discards an unfinished edit. The color palette follows Windows, including high contrast colors. The title bar retains its native window buttons. Changes are saved in `%LOCALAPPDATA%\Sovushka\settings.ini`. **Restore defaults** resets this file's options. Use **Start at sign-in** in the tray menu to add or remove a shortcut in your Windows Startup folder. **Check for updates…** opens an update prompt. **Notify me about updates** enables a daily version check. Downloads always require an explicit choice.

| Input | Response |
| --- | --- |
| Move | Chase with distance-dependent speed and grounded turns |
| Left click | Kick with the nearer boot |
| Right click | Tap with the nearer wing |
| Middle button | Wing flutter |
| Drag with the left button | Hold on and scramble behind the moving target |
| Wheel or horizontal wheel | Curl, roll, pause briefly, then get up |
| Click while far behind | Blink across the gap, or slide for a shorter approach |
| Wait for 20 seconds | Lie down and eventually stop requesting frames |

The **Make room for typing** option reacts to the foreground Win32 caret rectangle and its movement notifications. Moving away or clicking resumes pursuit. Apps with custom editors, including some Chromium views and input-method panels, may expose no useful caret. It never requests keystrokes, clipboard contents or document text. Precision touchpad gestures depend on the wheel events delivered by the driver. This preview does not intercept Windows desktop switching.

### Mouse effects and behavior

**Test** previews mouse effects in Settings. Try a short click, a long drag, a wheel roll or a right-wing tap. **Next pose** cycles through pride, catching her breath, a pounce, a sleepy protest, a wave and a runaway letter. **0.5×** and **1×** change only the preview. **Stop** returns to the previous desktop pause state.

The shared Rust controller watches for three nearby short kicks, a drag of 2.8 character heights, two quick escapes with a visible ball, or a nudge after deep sleep. **Behavior…** has independent switches for these reactions and the short idle stories. Both start on. The live mesh uses the same bilateral posture tables, secondary motion and reach solver as macOS. A second 144-frame fallback sheet covers the new performances in **Baked**.

Full-screen and presentation pauses start off. The first uses foreground window geometry and the shell's [notification state](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state). On Windows 10 version 2004 and later the presentation switch also requests [capture exclusion](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity) for the companion overlays. Neither setting guarantees concealment in every capture tool. Use **Pause** before recording. **Pause in the last app** saves only the executable name in `quiet-apps.txt` next to the settings file. Apps with the same base name share a rule. **Clear list** removes all rules.

Text drags are identified by an I-beam at press time. The caret reserves an estimated area above or below the line for the input method. Popup avoidance uses menu open and close notifications, where provided. The app does not extract text.

### Optional cursor experiment

The standard ZIP excludes the replacement module and the installer API. The separate [Cursor Lab guide](CURSOR-LAB.md) covers the **fixed** ball experiment and recovery risks. It affects the normal arrow for the Windows session through [SetSystemCursor](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setsystemcursor). It never writes a cursor preference. The shell asks for confirmation on every activation. Do not rely on the guard as a guarantee of crash recovery.

## Self-check

From PowerShell in the extracted folder, run the following. The check uses its own hidden settings panel and off-screen layered windows. It checks signatures of the window styles, hit testing, position reuse, sliders, pause and sleep logic. It neither drives the physical pointer nor saves settings.

```powershell
$p = Start-Process .\Sovushka.exe -ArgumentList '--self-test', 'check.txt' -Wait -PassThru
Get-Content .\check.txt
$p.ExitCode
```

An exit code of zero and a final `PASS` indicate success for these checks. A foreground switch during the check can invalidate its activation assertion.

## Build from source

Use a current stable 64-bit Rust toolchain (tested with Rust 1.101.0) with the Visual Studio C++ Build Tools and Windows SDK. Run these commands at the source root in an x64 Developer PowerShell with `rc.exe` on PATH. The workspace shares the controller in `packages/core`. The separate Windows manifest selects the native application. The first build fetches Cargo dependencies. A populated cache also works with `--offline`.

```powershell
cargo test --locked --lib
Set-Location apps/windows
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release -- --test-threads=1
cargo build --locked --release
..\..\target\release\sovushka-windows.exe
```

The native tests create an ephemeral tray icon, register a mouse-only input sink and remove it, exercise the hidden panel at four scales and run an isolated child that exits without Rust destructors. `SOVUSHKA_QA_DIR` can point to an existing directory to save PNGs of the test panel. No external window is captured. The four reference scales cover 96, 120, 144 and 192 DPI, both light and dark. Separate fixtures exercise typed values, capture cancellation, the mode selectors and restoration of defaults.

For a cross-build on an Apple Silicon Mac, install the stable Rust target and put the [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261215) UCRT tools on PATH. Keep Apple Clang first for Mac builds. Run the following in the project root.

```sh
rustup target add x86_64-pc-windows-gnullvm
export PATH="$PATH:/path/to/llvm-mingw/bin"
export CARGO_TARGET_DIR="$PWD/target/windows"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="--remap-path-prefix=$PWD=. -C link-arg=-Wl,--no-insert-timestamp"
cargo build --manifest-path apps/windows/Cargo.toml --target x86_64-pc-windows-gnullvm --release --locked --bins --examples
python3 tools/windows/package.py "$CARGO_TARGET_DIR/x86_64-pc-windows-gnullvm/release/sovushka-windows.exe"
```

`build.rs` reads the existing 36-joint skin, motion tracks and project artwork. It creates texture mip levels, premultiplied glyph sheets, a 180-frame base atlas and a 144-frame expression atlas and Windows resources. PNG and JPEG decoders are build tools. All live artwork is linked into the executable. The portable Rust renderer shares a single pose controller with the Mac build. The independent settings, input and Win32 presentation code is under `apps/windows/src/platform`.

The following optional commands build and package the experiment separately. Package the standard executable first, because a feature build reuses the same Cargo output path. The packaging check parses the PE import directory and rejects either executable in the wrong package. Only the standard app is used for performance runs.

```sh
cargo build --manifest-path apps/windows/Cargo.toml --target x86_64-pc-windows-gnullvm --release --locked --features cursor-lab
python3 tools/windows/package.py --cursor-lab "$CARGO_TARGET_DIR/x86_64-pc-windows-gnullvm/release/sovushka-windows.exe"
```

For guard process tests on a Windows machine, run `cargo test --manifest-path apps/windows/Cargo.toml --features cursor-lab --release -- --test-threads=1`. The test build substitutes kernel events for pointer changes. Both normal and forced process exit are exercised. Passing these tests cannot confirm a real pointer write or recovery on Windows.

## Performance fixture

Run each command with the normal companion closed. The benchmark posts synthetic samples only to its own hidden sink. Each command takes about four minutes. The test records the primary display's refresh and DPI, using a fixed virtual field and small off-screen Win32 surfaces. To measure with the ball enabled, append `'ball'` to the argument list.

```powershell
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','mesh.csv','60','mesh' -Wait
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','baked.csv','60','baked' -Wait
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','ball.csv','60','mesh','ball' -Wait
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','baked-ball.csv','60','baked','ball' -Wait
Start-Process .\Sovushka.exe -ArgumentList '--benchmark','ball-repeat.csv','60','mesh','ball' -Wait
```

The CSV reports per-scene event counts, pose and surface work, process and thread CPU, sampled private commit when available, wait returns, and P50/P95/P99 in milliseconds. Input latency runs from the newest dequeued sample to the return of the submission calls. Post latency also includes time queued. Work time covers sampling, rendering and submission. No metric captures visible screen latency. Probe results exclude the live tray, physical raw events and the desktop compositor's final scanout.

## Visual proofs

Run `cargo run --manifest-path apps/windows/Cargo.toml --release --example proof -- proof.png` to render the pose and size sheet. The first two rows show skinned poses. The lower rows compare real-time and baked frames from 32 to 160 logical pixels. The optional Apple-hosted replay uses `apps/windows/qa/replay.sh` to feed the Windows executable's rendered frames to the existing offline H.264 encoder. The artwork contains no screen recording or audio.



## Settings artwork and walkthrough

Settings uses the active Windows color palette. The older artwork in `apps/windows/art/airmail.png` is retained for rendering tests. The character and sphere come from the separate transparent rig renders `art/runtime/assets/perch.png` and `art/runtime/assets/ball.png`. Their sizes, shadows, positions and caption update as controls change. The desktop mesh and its input thread are independent of these panel resources. The build host filters the sprites into premultiplied mip levels. The UI releases its two scratch bitmaps and scene cache on hide.

The checked-in PNG is sufficient for a Windows build. To regenerate it after an artwork change, run the following at the project root on macOS.

```sh
mkdir -p work
clang -O2 -Wall -Werror -fobjc-arc -framework AppKit apps/windows/qa/airmail.m -o work/airmail
work/airmail apps/windows/art/airmail.png
```

For the silent 20-second walkthrough, configure LLVM-MinGW and the Rust target as above. Set `WINE_BIN` to the Wine binary directory and `WINEPREFIX` to an isolated prefix outside the project. Run `bash apps/windows/qa/settings-replay.sh`. The test executable sends control messages to its own hidden panel, prints the client area and paints a cursor icon onto each private bitmap. The Apple-hosted encoder checks all 500 frames and writes `dist/Sovushka-Windows-settings.mp4`. No desktop capture is involved.
