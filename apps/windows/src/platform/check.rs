//! Self-checks use private windows outside the virtual desktop. No test
//! moves the system pointer, emits a keystroke or alters saved preferences.
use super::*;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::PathBuf;

pub(super) fn command(arg: &OsStr) -> Result<(), String> {
    let output = std::env::args_os()
        .nth(2)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("Sovushka-check.txt"));
    if arg == "--benchmark" {
        return super::bench::run(output);
    }
    if arg != "--self-test" {
        return Err("Use --self-test [report-path]".into());
    }
    let mut report = format!("Sovushka {}\n", env!("CARGO_PKG_VERSION"));
    let result = run(&mut report);
    if let Err(e) = &result {
        let _ = writeln!(report, "FAIL {e}");
    } else {
        report.push_str("PASS\n");
    }
    std::fs::write(output, &report).map_err(|e| e.to_string())?;
    result
}
fn run(report: &mut String) -> Result<(), String> {
    let clock = Clock::new()?;
    let sink = host()?;
    let mut displays = Monitors::new(sink.0);
    let primary = displays.at([0, 0]);
    let _ = writeln!(report, "Primary display {primary:?}");
    // Exercise the early Windows 10 path even on a modern test machine.
    let legacy = compat::Api::default();
    let dpi = legacy.dpi(sink.0);
    let frame = legacy.frame(WS_CAPTION | WS_SYSMENU, WS_EX_CONTROLPARENT, dpi);
    if dpi == 0 || frame[1] <= 0 {
        return Err("Legacy monitor or caption metrics unavailable".into());
    }
    let _ = writeln!(
        report,
        "Windows build {}, legacy DPI {dpi}, frame {frame:?} OK",
        compat::api().build
    );
    let foreground = unsafe { GetForegroundWindow() };
    ui::check()?;
    report.push_str("Hidden English settings, slider capture, independent values, defaults OK\n");
    let mut gate = Gate::default();
    gate.update(SESSION, WTS_SESSION_LOCK);
    gate.update(POWER, PBT_APMRESUMEAUTOMATIC);
    if !gate.blocked() {
        return Err("Display wake bypassed lock".into());
    }
    gate.update(PAUSE, 1);
    gate.update(SESSION, WTS_SESSION_UNLOCK);
    if !gate.blocked() {
        return Err("Unlock bypassed manual pause".into());
    }
    gate.update(PAUSE, 0);
    if gate.blocked() {
        return Err("Resume failed".into());
    }
    report.push_str("Synthetic lock, power, manual pause and resume order OK\n");
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) } - 5000;
    let mut desktop = Desktop::new([left, 0])?;
    let screen = Display::default();
    let options = Options {
        height: 96,
        diameter: 19,
        ball: true,
        ..Default::default()
    };
    let mut c = Controller::new(options, screen, [480, 360], 0.);
    let mut stage = Stage::new(false);
    let mut draws = 0;
    for i in 0..96 {
        let now = i as f64 / 60.;
        let kind = match i {
            10 => 1,
            12 => 2,
            23 => 3,
            35 => 1,
            47 => 2,
            56..=61 => 4,
            71 => 10,
            73 => 11,
            _ => 0,
        };
        c.event(
            Event {
                time: now,
                kind,
                point: [480 + 4 * i, 360 + i],
            },
            screen,
        );
        let f = c.tick(now);
        let frame = stage.draw(&f);
        desktop.present(&frame)?;
        desktop.check()?;
        draws += frame.paints;
    }
    let counts = desktop.counts;
    if counts.positions == 0 || counts.uploads == 0 {
        return Err("Position-only and upload paths were not both used".into());
    }
    let _=writeln!(report,"Layer styles, hit test, geometry, nonactivation, motion and actions OK\nLayer paints {draws}, uploads {}, position-only {}",counts.uploads,counts.positions);
    let before = desktop.counts;
    let mut now = 1.6;
    for _ in 0..1500 {
        let Some(t) = c.deadline() else {
            break;
        };
        now = t.max(now + 0.0001);
        let f = c.tick(now);
        desktop.present(&stage.draw(&f))?;
    }
    if c.deadline().is_some() || now < 20. {
        return Err("A sleep deadline survived".into());
    }
    let _ = writeln!(
        report,
        "Synthetic settled sleep with no deadline after {now:.2} s and {} uploads",
        desktop.counts.uploads - before.uploads
    );
    desktop.hide();
    desktop.check()?;
    if unsafe { GetForegroundWindow() } != foreground {
        return Err("Foreground changed during the check".into());
    }
    let _ = writeln!(report, "Self-check wall time {:.3} s", clock.now());
    Ok(())
}
