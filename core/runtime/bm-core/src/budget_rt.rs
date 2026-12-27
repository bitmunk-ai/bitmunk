//! Thread-local `@budget` execution limit tracking for Bitmunk (`bm-core`).

use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::atomic::{AtomicUsize, Ordering};

static BUDGET_ACTIVE_THREADS: AtomicUsize = AtomicUsize::new(0);

struct BudgetFrame {
    max_steps: i64,
    max_heap_allocs: i64,
    max_buffer_copies: i64,
    steps: i64,
    heap_allocs: i64,
    buffer_copies: i64,
    label: String,
    file: String,
    line: i32,
}

struct BudgetState {
    frames: Vec<BudgetFrame>,
    last_err: CString,
    last_file: CString,
    last_line: i32,
}

impl BudgetState {
    fn new() -> Self {
        Self {
            frames: Vec::new(),
            last_err: CString::new("").unwrap(),
            last_file: CString::new("").unwrap(),
            last_line: 0,
        }
    }
}

thread_local! {
    static BUDGET: RefCell<BudgetState> = RefCell::new(BudgetState::new());
}

fn cstr_to_string(ptr: *const c_char, fallback: &str) -> String {
    if ptr.is_null() {
        return fallback.to_string();
    }
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

fn make_cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "")).unwrap())
}

fn check_frame_breach(f: &BudgetFrame) -> Option<String> {
    if f.max_steps >= 0 && f.steps > f.max_steps {
        return Some(format!(
            "@budget breach in {}: steps={} > max_steps={}",
            f.label, f.steps, f.max_steps
        ));
    }
    if f.max_heap_allocs >= 0 && f.heap_allocs > f.max_heap_allocs {
        return Some(format!(
            "@budget breach in {}: heap_allocs={} > max_heap_allocs={}",
            f.label, f.heap_allocs, f.max_heap_allocs
        ));
    }
    if f.max_buffer_copies >= 0 && f.buffer_copies > f.max_buffer_copies {
        return Some(format!(
            "@budget breach in {}: buffer_copies={} > max_buffer_copies={}",
            f.label, f.buffer_copies, f.max_buffer_copies
        ));
    }
    None
}

unsafe fn write_err_out(
    st: &mut BudgetState,
    msg: String,
    file: String,
    line: i32,
    out_msg: *mut *const c_char,
    out_file: *mut *const c_char,
    out_line: *mut i32,
) {
    st.last_err = make_cstr(&msg);
    st.last_file = make_cstr(&file);
    st.last_line = line;
    if !out_msg.is_null() {
        *out_msg = st.last_err.as_ptr();
    }
    if !out_file.is_null() {
        *out_file = st.last_file.as_ptr();
    }
    if !out_line.is_null() {
        *out_line = st.last_line;
    }
}

#[inline(always)]
pub(crate) fn budget_record_alloc() {
    if BUDGET_ACTIVE_THREADS.load(Ordering::Relaxed) == 0 {
        return;
    }
    let _ = BUDGET.try_with(|cell| {
        if let Ok(mut st) = cell.try_borrow_mut() {
            for f in &mut st.frames {
                f.heap_allocs = f.heap_allocs.saturating_add(1);
            }
        }
    });
}

#[inline(always)]
pub(crate) fn budget_record_copy() {
    if BUDGET_ACTIVE_THREADS.load(Ordering::Relaxed) == 0 {
        return;
    }
    let _ = BUDGET.try_with(|cell| {
        if let Ok(mut st) = cell.try_borrow_mut() {
            for f in &mut st.frames {
                f.buffer_copies = f.buffer_copies.saturating_add(1);
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn bm_budget_is_active() -> bool {
    if BUDGET_ACTIVE_THREADS.load(Ordering::Relaxed) == 0 {
        return false;
    }
    BUDGET
        .try_with(|cell| cell.try_borrow().map(|st| !st.frames.is_empty()).unwrap_or(false))
        .unwrap_or(false)
}

#[no_mangle]
pub extern "C" fn bm_budget_enter(
    label: *const c_char,
    file: *const c_char,
    line: i32,
    max_steps: i64,
    max_heap_allocs: i64,
    max_buffer_copies: i64,
) {
    let lbl = cstr_to_string(label, "<fn>");
    let fl = cstr_to_string(file, "?");
    BUDGET.with(|cell| {
        let mut st = cell.borrow_mut();
        let was_empty = st.frames.is_empty();
        st.frames.push(BudgetFrame {
            max_steps,
            max_heap_allocs,
            max_buffer_copies,
            steps: 0,
            heap_allocs: 0,
            buffer_copies: 0,
            label: lbl,
            file: fl,
            line,
        });
        if was_empty {
            BUDGET_ACTIVE_THREADS.fetch_add(1, Ordering::Relaxed);
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn bm_budget_step(
    out_msg: *mut *const c_char,
    out_file: *mut *const c_char,
    out_line: *mut i32,
) -> bool {
    if BUDGET_ACTIVE_THREADS.load(Ordering::Relaxed) == 0 {
        return true;
    }
    BUDGET.with(|cell| {
        let mut st = cell.borrow_mut();
        if st.frames.is_empty() {
            return true;
        }
        for f in &mut st.frames {
            f.steps = f.steps.saturating_add(1);
        }
        let mut breach: Option<(String, String, i32)> = None;
        for f in st.frames.iter().rev() {
            if let Some(msg) = check_frame_breach(f) {
                breach = Some((msg, f.file.clone(), f.line));
                break;
            }
        }
        if let Some((msg, file, line)) = breach {
            write_err_out(&mut st, msg, file, line, out_msg, out_file, out_line);
            return false;
        }
        true
    })
}

#[no_mangle]
pub unsafe extern "C" fn bm_budget_exit(
    out_msg: *mut *const c_char,
    out_file: *mut *const c_char,
    out_line: *mut i32,
) -> bool {
    BUDGET.with(|cell| {
        let mut st = cell.borrow_mut();
        let Some(frame) = st.frames.pop() else {
            return true;
        };
        if st.frames.is_empty() {
            BUDGET_ACTIVE_THREADS.fetch_sub(1, Ordering::Relaxed);
        }
        if let Some(msg) = check_frame_breach(&frame) {
            write_err_out(&mut st, msg, frame.file, frame.line, out_msg, out_file, out_line);
            return false;
        }
        true
    })
}

#[no_mangle]
pub extern "C" fn bm_budget_reset() {
    let _ = BUDGET.try_with(|cell| {
        if let Ok(mut st) = cell.try_borrow_mut() {
            if !st.frames.is_empty() {
                st.frames.clear();
                BUDGET_ACTIVE_THREADS.fetch_sub(1, Ordering::Relaxed);
            }
            st.last_err = make_cstr("");
            st.last_file = make_cstr("");
            st.last_line = 0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn budget_steps_allocs_copies_nested_and_reset() {
        bm_budget_reset();
        assert!(!bm_budget_is_active());
        let lbl = CString::new("outer").unwrap();
        let inner_lbl = CString::new("inner").unwrap();
        let file = CString::new("demo.bm").unwrap();

        bm_budget_enter(lbl.as_ptr(), file.as_ptr(), 12, 3, 2, 1);
        assert!(bm_budget_is_active());
        let mut msg: *const c_char = ptr::null();
        let mut fl: *const c_char = ptr::null();
        let mut ln: i32 = 0;
        unsafe {
            assert!(bm_budget_step(&mut msg, &mut fl, &mut ln));
            assert!(bm_budget_step(&mut msg, &mut fl, &mut ln));
            bm_budget_enter(inner_lbl.as_ptr(), file.as_ptr(), 20, 10, 5, 5);
            budget_record_alloc();
            budget_record_alloc();
            budget_record_alloc();
            assert!(bm_budget_exit(&mut msg, &mut fl, &mut ln));
            assert!(!bm_budget_exit(&mut msg, &mut fl, &mut ln));
            let err = CStr::from_ptr(msg).to_string_lossy().into_owned();
            assert_eq!(err, "@budget breach in outer: heap_allocs=3 > max_heap_allocs=2");
            assert_eq!(CStr::from_ptr(fl).to_string_lossy(), "demo.bm");
            assert_eq!(ln, 12);
        }
        assert!(!bm_budget_is_active());

        bm_budget_enter(lbl.as_ptr(), file.as_ptr(), 7, 1, -1, 0);
        unsafe {
            assert!(bm_budget_step(&mut msg, &mut fl, &mut ln));
            assert!(!bm_budget_step(&mut msg, &mut fl, &mut ln));
            let err = CStr::from_ptr(msg).to_string_lossy().into_owned();
            assert_eq!(err, "@budget breach in outer: steps=2 > max_steps=1");
        }
        bm_budget_reset();
        assert!(!bm_budget_is_active());

        bm_budget_enter(lbl.as_ptr(), file.as_ptr(), 9, -1, -1, 0);
        budget_record_copy();
        unsafe {
            assert!(!bm_budget_exit(&mut msg, &mut fl, &mut ln));
            let err = CStr::from_ptr(msg).to_string_lossy().into_owned();
            assert_eq!(err, "@budget breach in outer: buffer_copies=1 > max_buffer_copies=0");
        }
    }
}
