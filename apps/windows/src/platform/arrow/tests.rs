//! No test binary imports SetSystemCursor. A pair of local kernel events
//! substitutes for the shared arrow slot. Cursor copying, rasterization,
//! process lifetime, the wait objects and the rollback path are real.
use super::*;
use std::cell::Cell;
static TEST_BANK: std::sync::Mutex<()> = std::sync::Mutex::new(());
thread_local! {
    static SIM:Cell<Option<(HANDLE,HANDLE,Shape)>>=const{Cell::new(None)};
    static FOREIGN:Cell<bool>=const{Cell::new(false)};
}
pub(super) fn bank() -> u32 {
    std::env::var("OWL_FAKE_BANK")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(std::process::id)
}
fn setup(create: bool, d: u32) -> (Handle, Handle) {
    let active = event(bank(), "MockBall", create).unwrap();
    let restored = event(bank(), "MockRestored", create).unwrap();
    let original = shape(borrowed()).unwrap();
    let red = Cursor::ball(original.width, d).unwrap();
    SIM.set(Some((active.0, restored.0, shape(red.0).unwrap())));
    (active, restored)
}
pub(super) fn read_fake() -> Option<Shape> {
    let (active, _, mut red) = SIM.get()?;
    if FOREIGN.get() {
        red.signature ^= 42;
        return Some(red);
    }
    // SAFETY: handles are retained in this test's local scope.
    (unsafe { WaitForSingleObject(active, 0) } == WAIT_OBJECT_0).then_some(red)
}
pub(super) fn write_fake(image: &Cursor) -> bool {
    let Some((active, restored, red)) = SIM.get() else {
        return false;
    };
    if FOREIGN.get() {
        panic!("Overwrote an external choice");
    }
    // SAFETY: these are disposable test-only handles.
    unsafe {
        if shape(image.0) == Some(red) {
            ResetEvent(restored);
            SetEvent(active) != 0
        } else {
            ResetEvent(active);
            SetEvent(restored) != 0
        }
    }
}
#[test]
fn guard_entry() {
    if std::env::var_os("OWL_GUARD_PID").is_none() {
        return;
    }
    let read = |k: &str| std::env::var(k).unwrap().parse::<u64>().unwrap();
    let d = read("OWL_GUARD_D") as u32;
    let _events = setup(false, d);
    assert!(child_process(
        read("OWL_GUARD_PID") as u32,
        d,
        read("OWL_BACK"),
        read("OWL_RED")
    )
    .is_some());
}
#[test]
fn cursor_is_visible_and_centered_without_changing_system_state() {
    let before = current();
    for edge in [24, 32, 48, 64, 96, 128] {
        let c = Cursor::ball(edge, 19).unwrap();
        let data = shape(c.0).unwrap();
        assert_eq!((data.x, data.y), (edge as u32 / 2, edge as u32 / 2));
        let copy = Cursor::duplicate(c.0).unwrap();
        assert_eq!(shape(copy.0), Some(data));
        let im = sovushka_windows::cursor_image(edge as usize, 19.);
        let mid = im.edge / 2;
        assert_eq!(im.pixels[mid * im.edge + mid] >> 24, 255);
        assert!(im.pixels.iter().filter(|v| **v >> 24 > 245).count() > 60);
    }
    assert_eq!(before, current());
}
fn dpi_diameter() -> u32 {
    (19 * unsafe { GetDpiForSystem() }.clamp(96, 480) + 48) / 96
}
#[test]
fn backup_survives_normal_exit_guard_death_and_external_choice() {
    let _exclusive = TEST_BANK.lock().unwrap();
    let _events = setup(true, dpi_diameter());
    let original = current().unwrap();
    {
        let lease = Lease::start(19).unwrap();
        assert_eq!(current(), Some(lease.backup.target));
        assert!(lease.alive());
        assert!(lease.owns_arrow());
        FOREIGN.set(true);
        assert!(!lease.owns_arrow());
        FOREIGN.set(false);
    }
    assert_eq!(current(), Some(original));
    {
        let mut lease = Lease::start(19).unwrap();
        lease.watcher.kill().unwrap();
        lease.watcher.wait().unwrap();
        assert!(!lease.alive());
    }
    assert_eq!(current(), Some(original));
    let backup = Backup::prepare(dpi_diameter()).unwrap();
    FOREIGN.set(true);
    assert!(backup.restore());
    assert!(!backup.install());
    FOREIGN.set(false);
    SIM.set(None);
}
#[test]
fn abrupt_owner_exit_restores_the_mock_arrow() {
    let _exclusive = TEST_BANK.lock().unwrap();
    if std::env::var_os("OWL_MOCK_ABRUPT").is_some() {
        let _events = setup(false, dpi_diameter());
        let _lease = Lease::start(19).unwrap();
        assert_ne!(current(), shape(borrowed()));
        // This kills only our own fixture without running any Rust drops.
        std::process::exit(12);
    }
    let (_active, restored) = setup(true, dpi_diameter());
    let result = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "platform::arrow::tests::abrupt_owner_exit_restores_the_mock_arrow",
            "--nocapture",
        ])
        .env("OWL_MOCK_ABRUPT", "1")
        .env("OWL_FAKE_BANK", bank().to_string())
        .status()
        .unwrap();
    assert_eq!(result.code(), Some(12));
    // SAFETY: the owner process's lifetime is independent of this event.
    assert_eq!(
        unsafe { WaitForSingleObject(restored.0, 5000) },
        WAIT_OBJECT_0
    );
    assert_eq!(current(), shape(borrowed()));
    SIM.set(None);
}
