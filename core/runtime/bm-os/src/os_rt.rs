//! OS, IO, filesystem, environment, CLI argument, and subprocess helpers for Bitmunk (`bm-os`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::c_void;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use bm_core::{
    bm_arc_alloc, bm_arc_release, bm_bytes_from_raw, bm_instant_unix_ms, bm_list_from_bm_strs,
    bm_list_get, bm_list_len, bm_list_new, bm_list_push, bm_list_release, bm_mock_clock_clear,
    bm_mock_rand_clear, bm_str_release, is_valid_utf8_fast, list_elem_size, write_err, BmBytes,
    BmList, BmStr,
};

// ============================================================================
// Scoped OS / Env / FS / IO / Proc Test Doubles
// ============================================================================

#[derive(Default)]
struct OsMockState {
    env_mocked: bool,
    env_map: HashMap<Vec<u8>, Vec<u8>>,
    fs_mocked: bool,
    vfs_files: BTreeMap<String, (Vec<u8>, i64)>,
    vfs_dirs: BTreeSet<String>,
    io_mode: i32,
    stdout_buf: Vec<u8>,
    stderr_buf: Vec<u8>,
    proc_mocked: bool,
    proc_map: HashMap<Vec<u8>, (Vec<u8>, i32)>,
}

static OS_MOCK_ACTIVE: AtomicBool = AtomicBool::new(false);
static OS_MOCK_STATE: OnceLock<Mutex<OsMockState>> = OnceLock::new();

fn os_mock_state() -> &'static Mutex<OsMockState> {
    OS_MOCK_STATE.get_or_init(|| Mutex::new(OsMockState::default()))
}

fn norm_vfs_path(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() || s == "." {
        return "/".to_string();
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in s.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop();
        } else {
            parts.push(seg);
        }
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

fn vfs_parent_dirs(path: &str) -> Vec<String> {
    let mut out = vec!["/".to_string()];
    let mut cur = String::new();
    for seg in path.trim_start_matches('/').split('/') {
        if seg.is_empty() {
            continue;
        }
        cur.push('/');
        cur.push_str(seg);
        out.push(cur.clone());
    }
    out.pop();
    out
}

fn vfs_register_parents(dirs: &mut BTreeSet<String>, path: &str) {
    for d in vfs_parent_dirs(path) {
        dirs.insert(d);
    }
}

#[no_mangle]
pub extern "C" fn bm_os_mock_begin() {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    *g = OsMockState::default();
    OS_MOCK_ACTIVE.store(true, Ordering::SeqCst);
}

#[no_mangle]
pub extern "C" fn bm_os_mock_end() {
    OS_MOCK_ACTIVE.store(false, Ordering::SeqCst);
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    *g = OsMockState::default();
    drop(g);
    bm_mock_clock_clear();
    bm_mock_rand_clear();
}

#[no_mangle]
pub extern "C" fn bm_mock_env_enable() {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.env_mocked = true;
}

#[no_mangle]
pub extern "C" fn bm_mock_env_set(key: BmStr, val: BmStr) {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.env_mocked = true;
    g.env_map
        .insert(key.as_bytes().to_vec(), val.as_bytes().to_vec());
}

#[no_mangle]
pub extern "C" fn bm_mock_fs_enable() {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.fs_mocked = true;
    g.vfs_dirs.insert("/".to_string());
}

#[no_mangle]
pub extern "C" fn bm_mock_fs_set(path: BmStr, content: BmStr) {
    let norm = norm_vfs_path(&path.as_str_lossy());
    let now = bm_instant_unix_ms();
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.fs_mocked = true;
    vfs_register_parents(&mut g.vfs_dirs, &norm);
    g.vfs_files.insert(norm, (content.as_bytes().to_vec(), now));
}

#[no_mangle]
pub extern "C" fn bm_mock_io_set(mode: i32) {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.io_mode = mode;
}

#[no_mangle]
pub extern "C" fn bm_mock_proc_enable() {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.proc_mocked = true;
}

#[no_mangle]
pub extern "C" fn bm_mock_proc_set(cmd: BmStr, output: BmStr, exit_code: i32) {
    let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    g.proc_mocked = true;
    g.proc_map
        .insert(cmd.as_bytes().to_vec(), (output.as_bytes().to_vec(), exit_code));
}

#[no_mangle]
pub extern "C" fn bm_test_stdout() -> BmStr {
    if !OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        return BmStr::empty();
    }
    let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    BmStr::from_rust_bytes(&g.stdout_buf)
}

#[no_mangle]
pub extern "C" fn bm_test_stderr() -> BmStr {
    if !OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        return BmStr::empty();
    }
    let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
    BmStr::from_rust_bytes(&g.stderr_buf)
}

// ============================================================================
// OS / CLI / Filesystem / Subprocess
// ============================================================================

#[no_mangle]
pub extern "C" fn bm_io_println(msg: BmStr) {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.io_mode == 1 {
            return;
        }
        if g.io_mode == 2 {
            g.stdout_buf.extend_from_slice(msg.as_bytes());
            g.stdout_buf.push(b'\n');
            return;
        }
    }
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(msg.as_bytes());
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

#[no_mangle]
pub extern "C" fn bm_io_eprintln(msg: BmStr) {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.io_mode == 1 {
            return;
        }
        if g.io_mode == 2 {
            g.stderr_buf.extend_from_slice(msg.as_bytes());
            g.stderr_buf.push(b'\n');
            return;
        }
    }
    let mut err = std::io::stderr().lock();
    let _ = err.write_all(msg.as_bytes());
    let _ = err.write_all(b"\n");
    let _ = err.flush();
}

fn with_path<R>(s: BmStr, f: impl FnOnce(&Path) -> R) -> R {
    if let Ok(utf8) = std::str::from_utf8(s.as_bytes()) {
        f(Path::new(utf8))
    } else {
        let owned = s.as_str_lossy();
        f(Path::new(owned.as_ref()))
    }
}

fn read_file_single_alloc(path: &Path) -> std::io::Result<BmBytes> {
    let mut file = std::fs::File::open(path)?;
    let meta_len = file
        .metadata()
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len() as usize)
        .unwrap_or(0);
    if meta_len > 0 {
        let arc = unsafe { bm_arc_alloc(meta_len, None) };
        let dst = unsafe { std::slice::from_raw_parts_mut(arc as *mut u8, meta_len) };
        let mut filled = 0usize;
        while filled < meta_len {
            match file.read(&mut dst[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    unsafe { bm_arc_release(arc) };
                    return Err(e);
                }
            }
        }
        if filled < meta_len {
            if filled == 0 {
                unsafe { bm_arc_release(arc) };
                return Ok(BmBytes::empty());
            }
            return Ok(BmBytes {
                ptr: arc as *const u8,
                len: filled as u64,
                arc,
            });
        }
        let mut probe = [0u8; 1];
        loop {
            match file.read(&mut probe) {
                Ok(0) => {
                    return Ok(BmBytes {
                        ptr: arc as *const u8,
                        len: filled as u64,
                        arc,
                    });
                }
                Ok(n) => {
                    let mut vec = Vec::with_capacity(filled + n + 4096);
                    vec.extend_from_slice(&dst[..filled]);
                    vec.extend_from_slice(&probe[..n]);
                    unsafe { bm_arc_release(arc) };
                    file.read_to_end(&mut vec)?;
                    return Ok(unsafe { bm_bytes_from_raw(vec.as_ptr(), vec.len() as u64) });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    unsafe { bm_arc_release(arc) };
                    return Err(e);
                }
            }
        }
    }
    let mut vec = Vec::new();
    file.read_to_end(&mut vec)?;
    if vec.is_empty() {
        Ok(BmBytes::empty())
    } else {
        Ok(unsafe { bm_bytes_from_raw(vec.as_ptr(), vec.len() as u64) })
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_read_to_str(
    path: BmStr,
    out_content: *mut BmStr,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            match g.vfs_files.get(&norm) {
                Some((data, _)) => match std::str::from_utf8(data) {
                    Ok(s) => {
                        if !out_content.is_null() {
                            unsafe { *out_content = BmStr::from_rust_str(s) };
                        }
                        return true;
                    }
                    Err(e) => {
                        unsafe { write_err(out_err, &e.to_string()) };
                        return false;
                    }
                },
                None => {
                    unsafe { write_err(out_err, &format!("mock fs: file not found: {}", norm)) };
                    return false;
                }
            }
        }
    }
    let res = with_path(path, read_file_single_alloc);
    match res {
        Ok(bytes) => {
            if is_valid_utf8_fast(bytes.as_bytes()) {
                if !out_content.is_null() {
                    unsafe {
                        *out_content = BmStr {
                            ptr: bytes.ptr,
                            len: bytes.len,
                            arc: bytes.arc,
                        };
                    }
                } else if !bytes.arc.is_null() {
                    unsafe { bm_arc_release(bytes.arc) };
                }
                true
            } else {
                let msg = match std::str::from_utf8(bytes.as_bytes()) {
                    Err(e) => e.to_string(),
                    Ok(_) => "invalid UTF-8".to_string(),
                };
                if !bytes.arc.is_null() {
                    unsafe { bm_arc_release(bytes.arc) };
                }
                unsafe { write_err(out_err, &msg) };
                false
            }
        }
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_write_str(
    path: BmStr,
    content: BmStr,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            let now = bm_instant_unix_ms();
            vfs_register_parents(&mut g.vfs_dirs, &norm);
            g.vfs_files.insert(norm, (content.as_bytes().to_vec(), now));
            return true;
        }
    }
    let res = with_path(path, |p| {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(p, content.as_bytes())
    });
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_append_str(
    path: BmStr,
    content: BmStr,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            let now = bm_instant_unix_ms();
            vfs_register_parents(&mut g.vfs_dirs, &norm);
            let entry = g.vfs_files.entry(norm).or_insert_with(|| (Vec::new(), now));
            entry.0.extend_from_slice(content.as_bytes());
            entry.1 = now;
            return true;
        }
    }
    let res = with_path(path, |p| {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)?;
        file.write_all(content.as_bytes())
    });
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_read_bytes(
    path: BmStr,
    out_bytes: *mut BmBytes,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            match g.vfs_files.get(&norm) {
                Some((data, _)) => {
                    if !out_bytes.is_null() {
                        unsafe { *out_bytes = bm_bytes_from_raw(data.as_ptr(), data.len() as u64) };
                    }
                    return true;
                }
                None => {
                    unsafe { write_err(out_err, &format!("mock fs: file not found: {}", norm)) };
                    return false;
                }
            }
        }
    }
    let res = with_path(path, read_file_single_alloc);
    match res {
        Ok(data) => {
            if !out_bytes.is_null() {
                unsafe { *out_bytes = data };
            } else if !data.arc.is_null() {
                unsafe { bm_arc_release(data.arc) };
            }
            true
        }
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_write_bytes(
    path: BmStr,
    data: BmBytes,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            let now = bm_instant_unix_ms();
            vfs_register_parents(&mut g.vfs_dirs, &norm);
            g.vfs_files.insert(norm, (data.as_bytes().to_vec(), now));
            return true;
        }
    }
    let res = with_path(path, |p| {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(p, data.as_bytes())
    });
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_mkdir_all(path: BmStr, out_err: *mut BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            vfs_register_parents(&mut g.vfs_dirs, &norm);
            g.vfs_dirs.insert(norm);
            return true;
        }
    }
    let res = with_path(path, |p| std::fs::create_dir_all(p));
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub extern "C" fn bm_fs_exists(path: BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            return g.vfs_files.contains_key(&norm) || g.vfs_dirs.contains(&norm);
        }
    }
    with_path(path, |p| p.exists())
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_read_dir(
    path: BmStr,
    out_entries: *mut *mut BmList,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            if !g.vfs_dirs.contains(&norm) {
                unsafe { write_err(out_err, &format!("mock fs: dir not found: {}", norm)) };
                return false;
            }
            let prefix = if norm == "/" {
                "/".to_string()
            } else {
                format!("{}/", norm)
            };
            let mut names = BTreeSet::new();
            for k in g.vfs_files.keys().chain(g.vfs_dirs.iter()) {
                if let Some(rest) = k.strip_prefix(&prefix) {
                    if !rest.is_empty() && !rest.contains('/') {
                        names.insert(rest.to_string());
                    }
                }
            }
            let items: Vec<BmStr> = names.into_iter().map(|n| BmStr::from_rust_str(&n)).collect();
            let list = bm_list_from_bm_strs(&items);
            if !out_entries.is_null() {
                unsafe { *out_entries = list };
            } else {
                for s in items {
                    bm_str_release(s);
                }
                unsafe { bm_list_release(list) };
            }
            return true;
        }
    }
    let rd = match with_path(path, |p| std::fs::read_dir(p)) {
        Ok(rd) => rd,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            return false;
        }
    };
    let mut items: Vec<BmStr> = Vec::with_capacity(32);
    for entry_res in rd {
        match entry_res {
            Ok(entry) => {
                let fname = entry.file_name();
                #[cfg(unix)]
                let s = {
                    use std::os::unix::ffi::OsStrExt;
                    let raw = fname.as_bytes();
                    if raw == b"." || raw == b".." {
                        continue;
                    }
                    if is_valid_utf8_fast(raw) {
                        BmStr::from_rust_bytes(raw)
                    } else {
                        let lossy = fname.to_string_lossy();
                        BmStr::from_rust_bytes(lossy.as_bytes())
                    }
                };
                #[cfg(not(unix))]
                let s = {
                    let lossy = fname.to_string_lossy();
                    if lossy == "." || lossy == ".." {
                        continue;
                    }
                    BmStr::from_rust_bytes(lossy.as_bytes())
                };
                items.push(s);
            }
            Err(e) => {
                for s in items {
                    bm_str_release(s);
                }
                unsafe { write_err(out_err, &e.to_string()) };
                return false;
            }
        }
    }
    items.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let list = bm_list_from_bm_strs(&items);
    if !out_entries.is_null() {
        unsafe { *out_entries = list };
    } else {
        for s in items {
            bm_str_release(s);
        }
        unsafe { bm_list_release(list) };
    }
    true
}

#[no_mangle]
pub extern "C" fn bm_fs_is_dir(path: BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            return g.vfs_dirs.contains(&norm);
        }
    }
    with_path(path, |p| p.is_dir())
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_remove_file(path: BmStr, out_err: *mut BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            if g.vfs_files.remove(&norm).is_some() {
                return true;
            }
            unsafe { write_err(out_err, &format!("mock fs: file not found: {}", norm)) };
            return false;
        }
    }
    let res = with_path(path, |p| std::fs::remove_file(p));
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_rename(src: BmStr, dst: BmStr, out_err: *mut BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let sn = norm_vfs_path(&src.as_str_lossy());
            let dn = norm_vfs_path(&dst.as_str_lossy());
            match g.vfs_files.remove(&sn) {
                Some(v) => {
                    vfs_register_parents(&mut g.vfs_dirs, &dn);
                    g.vfs_files.insert(dn, v);
                    return true;
                }
                None => {
                    unsafe { write_err(out_err, &format!("mock fs: file not found: {}", sn)) };
                    return false;
                }
            }
        }
    }
    let res = with_path(src, |sp| with_path(dst, |dp| std::fs::rename(sp, dp)));
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_hard_link(src: BmStr, dst: BmStr, out_err: *mut BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let mut g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let sn = norm_vfs_path(&src.as_str_lossy());
            let dn = norm_vfs_path(&dst.as_str_lossy());
            if g.vfs_files.contains_key(&dn) {
                unsafe { write_err(out_err, &format!("mock fs: file exists: {}", dn)) };
                return false;
            }
            match g.vfs_files.get(&sn).cloned() {
                Some(v) => {
                    vfs_register_parents(&mut g.vfs_dirs, &dn);
                    g.vfs_files.insert(dn, v);
                    return true;
                }
                None => {
                    unsafe { write_err(out_err, &format!("mock fs: file not found: {}", sn)) };
                    return false;
                }
            }
        }
    }
    let res = with_path(src, |sp| with_path(dst, |dp| std::fs::hard_link(sp, dp)));
    match res {
        Ok(()) => true,
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_mtime_ms(
    path: BmStr,
    out_ms: *mut i64,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            match g.vfs_files.get(&norm) {
                Some((_, ms)) => {
                    if !out_ms.is_null() {
                        unsafe { *out_ms = *ms };
                    }
                    return true;
                }
                None => {
                    unsafe { write_err(out_err, &format!("mock fs: file not found: {}", norm)) };
                    return false;
                }
            }
        }
    }
    let res = with_path(path, |p| {
        let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
        let modified = meta.modified().map_err(|e| e.to_string())?;
        let dur = modified
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        Ok::<i64, String>(dur.as_millis() as i64)
    });
    match res {
        Ok(ms) => {
            if !out_ms.is_null() {
                unsafe { *out_ms = ms };
            }
            true
        }
        Err(msg) => {
            unsafe { write_err(out_err, &msg) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_fs_canonicalize(
    path: BmStr,
    out_val: *mut BmStr,
    out_err: *mut BmStr,
) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.fs_mocked {
            let norm = norm_vfs_path(&path.as_str_lossy());
            if g.vfs_files.contains_key(&norm) || g.vfs_dirs.contains(&norm) {
                if !out_val.is_null() {
                    unsafe { *out_val = BmStr::from_rust_str(&norm) };
                }
                return true;
            }
            unsafe { write_err(out_err, &format!("mock fs: path not found: {}", norm)) };
            return false;
        }
    }
    let res = with_path(path, |p| std::fs::canonicalize(p));
    match res {
        Ok(canon) => {
            if !out_val.is_null() {
                unsafe { *out_val = BmStr::from_rust_str(&canon.to_string_lossy()) };
            }
            true
        }
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_env_get(name: BmStr, out_val: *mut BmStr) -> bool {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.env_mocked {
            if let Some(val) = g.env_map.get(name.as_bytes()) {
                if !out_val.is_null() {
                    unsafe { *out_val = BmStr::from_rust_bytes(val) };
                }
                return true;
            }
            return false;
        }
    }
    let key = name.as_str_lossy();
    match std::env::var(key.as_ref()) {
        Ok(val) => {
            if !out_val.is_null() {
                unsafe { *out_val = BmStr::from_rust_str(&val) };
            }
            true
        }
        Err(_) => false,
    }
}

#[no_mangle]
pub extern "C" fn bm_env_cwd() -> BmStr {
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.env_mocked {
            if let Some(val) = g.env_map.get(&b"PWD"[..]) {
                return BmStr::from_rust_bytes(val);
            }
            return BmStr::from_rust_str("/mock");
        }
    }
    match std::env::current_dir() {
        Ok(p) => BmStr::from_rust_str(&p.to_string_lossy()),
        Err(_) => BmStr::from_rust_str("."),
    }
}

#[no_mangle]
pub extern "C" fn bm_cli_args() -> *mut BmList {
    let mut list = bm_list_new(std::mem::size_of::<BmStr>());
    for arg in std::env::args() {
        let s = BmStr::from_rust_str(&arg);
        unsafe { bm_list_push(&mut list, (&s as *const BmStr) as *const c_void) };
    }
    list
}

fn collect_proc_args(args: *const BmList) -> Vec<String> {
    let mut out = Vec::new();
    if !args.is_null() && unsafe { list_elem_size(args) } == std::mem::size_of::<BmStr>() {
        let n = unsafe { bm_list_len(args) };
        for i in 0..n {
            let mut s = BmStr::empty();
            if unsafe { bm_list_get(args, i, (&mut s as *mut BmStr) as *mut c_void) } {
                out.push(s.to_owned_string());
            }
        }
    }
    out
}

fn lookup_proc_mock(g: &OsMockState, program: &str, arg_vec: &[String]) -> Option<(Vec<u8>, i32)> {
    if !arg_vec.is_empty() {
        let full = format!("{} {}", program, arg_vec.join(" "));
        if let Some(v) = g.proc_map.get(full.as_bytes()) {
            return Some(v.clone());
        }
    }
    g.proc_map.get(program.as_bytes()).cloned()
}

#[no_mangle]
pub unsafe extern "C" fn bm_proc_run(
    cmd: BmStr,
    args: *const BmList,
    out_stdout: *mut BmStr,
    out_stderr: *mut BmStr,
    out_code: *mut i32,
    out_err: *mut BmStr,
) -> bool {
    let program = cmd.to_owned_string();
    let arg_vec = collect_proc_args(args);
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.proc_mocked {
            match lookup_proc_mock(&g, &program, &arg_vec) {
                Some((out, code)) => {
                    if !out_stdout.is_null() {
                        unsafe { *out_stdout = BmStr::from_rust_bytes(&out) };
                    }
                    if !out_stderr.is_null() {
                        unsafe { *out_stderr = BmStr::empty() };
                    }
                    if !out_code.is_null() {
                        unsafe { *out_code = code };
                    }
                    return true;
                }
                None => {
                    unsafe {
                        write_err(out_err, &format!("unmocked proc command: {}", program));
                    }
                    return false;
                }
            }
        }
    }
    let mut command = Command::new(&program);
    for a in &arg_vec {
        command.arg(a);
    }
    match command.output() {
        Ok(output) => {
            if !out_stdout.is_null() {
                unsafe { *out_stdout = BmStr::from_rust_bytes(&output.stdout) };
            }
            if !out_stderr.is_null() {
                unsafe { *out_stderr = BmStr::from_rust_bytes(&output.stderr) };
            }
            if !out_code.is_null() {
                unsafe { *out_code = output.status.code().unwrap_or(-1) };
            }
            true
        }
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_proc_exec_inherit(
    cmd: BmStr,
    args: *const BmList,
    out_code: *mut i64,
    out_err: *mut BmStr,
) -> bool {
    let program = cmd.to_owned_string();
    let arg_vec = collect_proc_args(args);
    if OS_MOCK_ACTIVE.load(Ordering::Relaxed) {
        let g = os_mock_state().lock().unwrap_or_else(|e| e.into_inner());
        if g.proc_mocked {
            match lookup_proc_mock(&g, &program, &arg_vec) {
                Some((_, code)) => {
                    if !out_code.is_null() {
                        unsafe { *out_code = code as i64 };
                    }
                    return true;
                }
                None => {
                    unsafe {
                        write_err(out_err, &format!("unmocked proc command: {}", program));
                    }
                    return false;
                }
            }
        }
    }
    let mut command = Command::new(&program);
    for a in &arg_vec {
        command.arg(a);
    }
    command
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    match command.status() {
        Ok(status) => {
            if !out_code.is_null() {
                unsafe { *out_code = status.code().unwrap_or(-1) as i64 };
            }
            true
        }
        Err(e) => {
            unsafe { write_err(out_err, &e.to_string()) };
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fs_rename_hard_link_and_read_utf8() {
        let base = std::env::temp_dir().join(format!("bm_os_opt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src = base.join("src.txt");
        let linked = base.join("linked.txt");
        let renamed = base.join("renamed.txt");
        let bad_utf8 = base.join("bad.bin");

        let src_s = BmStr::from_rust_str(src.to_str().unwrap());
        let linked_s = BmStr::from_rust_str(linked.to_str().unwrap());
        let renamed_s = BmStr::from_rust_str(renamed.to_str().unwrap());
        let bad_s = BmStr::from_rust_str(bad_utf8.to_str().unwrap());
        let mut err = BmStr::empty();

        unsafe {
            assert!(bm_fs_write_str(src_s, BmStr::from_rust_str("atomic-ok"), &mut err));
            assert!(bm_fs_hard_link(src_s, linked_s, &mut err));
            assert!(!bm_fs_hard_link(src_s, linked_s, &mut err));
            assert!(!err.to_owned_string().is_empty());
            bm_core::bm_str_release(err);
            err = BmStr::empty();

            assert!(bm_fs_rename(linked_s, renamed_s, &mut err));
            assert!(!bm_fs_exists(linked_s));
            assert!(bm_fs_exists(renamed_s));

            let mut out = BmStr::empty();
            assert!(bm_fs_read_to_str(renamed_s, &mut out, &mut err));
            assert_eq!(out.to_owned_string(), "atomic-ok");
            bm_core::bm_str_release(out);

            std::fs::write(&bad_utf8, [0xFFu8, 0xFEu8]).unwrap();
            assert!(!bm_fs_read_to_str(bad_s, &mut out, &mut err));
            assert!(!err.to_owned_string().is_empty());
            bm_core::bm_str_release(err);

            bm_core::bm_str_release(src_s);
            bm_core::bm_str_release(linked_s);
            bm_core::bm_str_release(renamed_s);
            bm_core::bm_str_release(bad_s);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn fs_append_str_creates_parent_and_appends() {
        let base = std::env::temp_dir().join(format!("bm_os_append_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let log = base.join("nested").join("events.log");
        let log_s = BmStr::from_rust_str(log.to_str().unwrap());
        let a_s = BmStr::from_rust_str("line1\n");
        let b_s = BmStr::from_rust_str("line2\n");
        let mut err = BmStr::empty();
        unsafe {
            assert!(bm_fs_append_str(log_s, a_s, &mut err));
            assert!(bm_fs_append_str(log_s, b_s, &mut err));
            let mut out = BmStr::empty();
            assert!(bm_fs_read_to_str(log_s, &mut out, &mut err));
            assert_eq!(out.to_owned_string(), "line1\nline2\n");
            bm_core::bm_str_release(out);
            bm_core::bm_str_release(log_s);
            bm_core::bm_str_release(a_s);
            bm_core::bm_str_release(b_s);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn os_mock_env_fs_io_proc_clock_rand_hermetic() {
        bm_os_mock_begin();
        bm_core::bm_mock_clock_set(1_700_000_000_000);
        bm_core::bm_mock_rand_set(42);
        let u1 = bm_core::bm_uuid_v4();
        bm_core::bm_mock_rand_set(42);
        let u2 = bm_core::bm_uuid_v4();
        assert_eq!(u1.bytes, u2.bytes);
        assert_eq!(u1.bytes[6] & 0xf0, 0x40);
        assert_eq!(u1.bytes[8] & 0xc0, 0x80);
        bm_core::bm_sleep_ms(500);
        assert_eq!(bm_instant_unix_ms(), 1_700_000_000_500);

        bm_mock_env_set(BmStr::from_rust_str("APP_ENV"), BmStr::from_rust_str("test"));
        let mut ev = BmStr::empty();
        assert!(unsafe { bm_env_get(BmStr::from_rust_str("APP_ENV"), &mut ev) });
        assert_eq!(ev.to_owned_string(), "test");
        assert!(!unsafe { bm_env_get(BmStr::from_rust_str("PATH"), &mut ev) });
        assert_eq!(bm_env_cwd().to_owned_string(), "/mock");

        bm_mock_fs_set(
            BmStr::from_rust_str("/cfg/limits.json"),
            BmStr::from_rust_str("{\"max\":5}"),
        );
        let mut err = BmStr::empty();
        let mut out = BmStr::empty();
        assert!(bm_fs_exists(BmStr::from_rust_str("/cfg/limits.json")));
        assert!(bm_fs_is_dir(BmStr::from_rust_str("/cfg")));
        assert!(unsafe {
            bm_fs_read_to_str(BmStr::from_rust_str("/cfg/limits.json"), &mut out, &mut err)
        });
        assert_eq!(out.to_owned_string(), "{\"max\":5}");
        let mut ms = 0i64;
        assert!(unsafe {
            bm_fs_mtime_ms(BmStr::from_rust_str("/cfg/limits.json"), &mut ms, &mut err)
        });
        assert_eq!(ms, 1_700_000_000_500);
        assert!(unsafe { bm_fs_remove_file(BmStr::from_rust_str("/cfg/limits.json"), &mut err) });
        assert!(!bm_fs_exists(BmStr::from_rust_str("/cfg/limits.json")));

        bm_mock_io_set(2);
        bm_io_println(BmStr::from_rust_str("hello"));
        bm_io_eprintln(BmStr::from_rust_str("warn"));
        assert_eq!(bm_test_stdout().to_owned_string(), "hello\n");
        assert_eq!(bm_test_stderr().to_owned_string(), "warn\n");

        bm_mock_proc_set(BmStr::from_rust_str("git"), BmStr::from_rust_str("deadbeef\n"), 0);
        let mut pout = BmStr::empty();
        let mut perr = BmStr::empty();
        let mut code = -1i32;
        assert!(unsafe {
            bm_proc_run(
                BmStr::from_rust_str("git"),
                std::ptr::null(),
                &mut pout,
                &mut perr,
                &mut code,
                &mut err,
            )
        });
        assert_eq!(pout.to_owned_string(), "deadbeef\n");
        assert_eq!(code, 0);
        assert!(!unsafe {
            bm_proc_run(
                BmStr::from_rust_str("rm"),
                std::ptr::null(),
                &mut pout,
                &mut perr,
                &mut code,
                &mut err,
            )
        });

        bm_os_mock_end();
        assert!(bm_env_cwd().to_owned_string() != "/mock");
    }
}


