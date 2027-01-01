//! Native update confirmation and progress. The download runs off the UI
//! thread. Windows still handles SmartScreen and the visible Setup wizard.
use super::*;
use sovushka_update::{Job, Prepared, Target};
use std::os::windows::ffi::OsStrExt;

const INSTALL: i32 = 1201;
const RELEASE_PAGE: i32 = 1202;
const LATER: i32 = 1203;

thread_local! {
    static SHOWING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn active() -> bool {
    SHOWING.get()
}

struct Download {
    job: Job,
    finished: Option<sovushka_update::Result<Prepared>>,
}

// SAFETY: TaskDialogIndirect is synchronous. The dialog owns no storage and
// receives a pointer to a live Download only on this UI thread. A queued
// Cancel from the user takes precedence over the completion message.
unsafe extern "system" fn tick(
    window: HWND,
    event: u32,
    _: WPARAM,
    _: LPARAM,
    context: isize,
) -> i32 {
    if event == TDN_TIMER as u32 && context != 0 {
        let task = &mut *(context as *mut Download);
        if task.finished.is_none() {
            if let Some(result) = task.job.poll() {
                task.finished = Some(result);
                SendMessageW(window, TDM_ENABLE_BUTTON as u32, IDOK as usize, 1);
                PostMessageW(window, TDM_CLICK_BUTTON as u32, IDOK as usize, 0);
            } else {
                let percent = task.job.percent();
                SendMessageW(window, TDM_SET_PROGRESS_BAR_POS as u32, percent as usize, 0);
            }
        }
    }
    if event == TDN_CREATED as u32 {
        // The extra button lets cancellation and completion have different
        // return codes. Keep it disabled until the worker has finished.
        SendMessageW(window, TDM_ENABLE_BUTTON as u32, IDOK as usize, 0);
    }
    0
}

unsafe fn page(h: HWND) {
    ShellExecuteW(
        h,
        w!("open"),
        wide(crate::services::LATEST).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}

unsafe fn failed(h: HWND, reason: &str) {
    let details = wide(&format!(
        "{reason}\n\nYour current version is still installed. Open the release page?"
    ));
    if MessageBoxW(
        h,
        details.as_ptr(),
        w!("Sovushka wasn’t updated"),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) == IDYES
    {
        page(h);
    }
}

unsafe fn transfer(h: HWND, version: &str) {
    let job = match Job::start(version, Target::Windows) {
        Ok(job) => job,
        Err(error) => return failed(h, error.message()),
    };
    let mut download = Download {
        job,
        finished: None,
    };
    let title = wide(&format!("Getting Sovushka {version}"));
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: h,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER,
        dwCommonButtons: TDCBF_OK_BUTTON | TDCBF_CANCEL_BUTTON,
        nDefaultButton: IDCANCEL,
        pszWindowTitle: w!("Sovushka Cursor"),
        pszMainInstruction: title.as_ptr(),
        pszContent: w!(
            "Checking the signed release and downloading Setup. You can cancel before Setup opens."
        ),
        lpCallbackData: (&mut download as *mut Download) as isize,
        pfCallback: Some(tick),
        ..Default::default()
    };
    let mut choice = 0;
    if TaskDialogIndirect(&config, &mut choice, null_mut(), null_mut()) < 0 {
        return failed(h, "Could not show the update window.");
    }
    if choice != IDOK {
        return;
    }
    let package = match download.finished.take() {
        Some(Ok(file)) => file,
        Some(Err(error)) => return failed(h, error.message()),
        None => return,
    };
    let file: Vec<u16> = package
        .path()
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    // Go through the shell so the Internet zone and OS approval UI apply.
    // No silent switch, elevated helper or shell command is used.
    let result = ShellExecuteW(h, w!("open"), file.as_ptr(), null(), null(), SW_SHOWNORMAL);
    if result as isize <= 32 {
        return failed(h, "Windows did not open Setup.");
    }
    package.hand_off();
    PostMessageW(STATE.get().host as HWND, QUIT, 0, 0);
}

pub(super) unsafe fn offer(h: HWND, version: &str) {
    if SHOWING.replace(true) {
        return;
    }
    let question = wide(&format!("Update to Sovushka {version}?"));
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: INSTALL,
            pszButtonText: w!("Update now"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: RELEASE_PAGE,
            pszButtonText: w!("Release page"),
        },
        TASKDIALOG_BUTTON {
            nButtonID: LATER,
            pszButtonText: w!("Later"),
        },
    ];
    let config=TASKDIALOGCONFIG {
        cbSize:size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent:h,
        dwFlags:TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle:w!("Sovushka Cursor"),
        pszMainInstruction:question.as_ptr(),
        pszContent:w!("Sovushka will verify the signed release, download Setup and quit when Setup opens. Finish the update in the wizard. If you use the portable ZIP, choose Release page to keep that format."),
        cButtons:buttons.len() as u32,
        pButtons:buttons.as_ptr(),
        nDefaultButton:LATER,
        ..Default::default()
    };
    let mut answer = 0;
    if TaskDialogIndirect(&config, &mut answer, null_mut(), null_mut()) < 0 {
        failed(h, "Could not show the confirmation window.");
    } else {
        match answer {
            INSTALL => transfer(h, version),
            RELEASE_PAGE => page(h),
            _ => {}
        }
    }
    SHOWING.set(false);
}
