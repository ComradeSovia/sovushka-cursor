//! C ABI shared by the AppKit and Qt clients. The worker has no UI pointers.
use sovushka_update::{Error, Job, Prepared, Target};
use std::ffi::{c_char, CStr, CString};

struct Transfer {
    job: Job,
    ready: Option<(Prepared, CString)>,
    error: Option<CString>,
}

// The version is a NUL-terminated string provided by the native UI.
#[no_mangle]
unsafe extern "C" fn sovia_update_start(version: *const c_char, target: u32) -> *mut Transfer {
    let empty = std::ptr::null_mut();
    if version.is_null() {
        return empty;
    }
    let Ok(tag) = (unsafe { CStr::from_ptr(version) }).to_str() else {
        return empty;
    };
    let Some(kind) = sovushka_update::TARGETS
        .into_iter()
        .find(|t| *t as u32 == target)
    else {
        return empty;
    };
    if !matches!(
        kind,
        Target::Mac | Target::Deb | Target::Rpm | Target::Arch | Target::Portable
    ) {
        return empty;
    }
    let Ok(job) = Job::start(tag, kind) else {
        return empty;
    };
    Box::into_raw(Box::new(Transfer {
        job,
        ready: None,
        error: None,
    }))
}

// All calls below are serialized by the native UI and borrow the live handle.
#[no_mangle]
unsafe extern "C" fn sovia_update_poll(pointer: *mut Transfer) -> i32 {
    let Some(task) = (unsafe { pointer.as_mut() }) else {
        return -1;
    };
    if task.ready.is_some() {
        return 100;
    }
    if task.error.is_some() {
        return -1;
    }
    let Some(result) = task.job.poll() else {
        return task.job.percent().into();
    };
    let failure = match result {
        Ok(prepared) => {
            if let Some(path) = prepared.path().to_str().and_then(|s| CString::new(s).ok()) {
                task.ready = Some((prepared, path));
                return 100;
            }
            Error::Storage
        }
        Err(e) => e,
    };
    task.error = CString::new(failure.message()).ok();
    -1
}

#[no_mangle]
unsafe extern "C" fn sovia_update_path(pointer: *mut Transfer) -> *const c_char {
    (unsafe { pointer.as_ref() })
        .and_then(|task| task.ready.as_ref())
        .map_or(std::ptr::null(), |(_, path)| path.as_ptr())
}

#[no_mangle]
unsafe extern "C" fn sovia_update_error(pointer: *mut Transfer) -> *const c_char {
    (unsafe { pointer.as_ref() })
        .and_then(|task| task.error.as_ref())
        .map_or(c"The update could not be started.".as_ptr(), |e| e.as_ptr())
}

#[no_mangle]
unsafe extern "C" fn sovia_update_finish(pointer: *mut Transfer, keep: i32) {
    if !pointer.is_null() {
        // The native owner relinquishes the handle exactly once.
        let mut task = unsafe { Box::from_raw(pointer) };
        if keep != 0 {
            if let Some((prepared, _)) = task.ready.take() {
                prepared.hand_off();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_version_or_target_before_network_access() {
        unsafe {
            assert!(sovia_update_start(c"0.0.1".as_ptr(), 1).is_null());
            assert!(sovia_update_start(c"1.0.0?".as_ptr(), 5).is_null());
            assert!(sovia_update_start(c"9.0.0".as_ptr(), 0).is_null());
            assert!(sovia_update_start(c"9.0.0".as_ptr(), 2).is_null());
            assert!(sovia_update_start(std::ptr::null(), 3).is_null());
            assert_eq!(sovia_update_poll(std::ptr::null_mut()), -1);
            assert!(sovia_update_path(std::ptr::null_mut()).is_null());
            sovia_update_finish(std::ptr::null_mut(), 0);
        }
    }
}
