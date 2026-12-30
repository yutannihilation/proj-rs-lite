//! Runtime glue for `wasm32-unknown-unknown`.
//!
//! PROJ, SQLite and libc++ are compiled against wasi-libc, which expects a
//! WASI host. A browser is not one, so instead of asking JavaScript to provide
//! `wasi_snapshot_preview1`, the handful of syscalls wasi-libc ends up
//! referencing are defined here. wasi-libc declares each import as an undefined
//! symbol named `__imported_wasi_snapshot_preview1_<name>`; because these
//! definitions satisfy those symbols at link time, they never become imports.
//!
//! PROJ runs with embedded resources only, so there is no real filesystem,
//! environment or stdio to emulate: everything reports "nothing there".

use core::ffi::c_void;
use std::sync::Once;

unsafe extern "C" {
    // Runs C/C++ static constructors (and wasi-libc's own initializers).
    fn __wasm_call_ctors();
}

/// Run C/C++ static constructors exactly once.
///
/// Referencing `__wasm_call_ctors` explicitly is also what stops wasm-ld from
/// wrapping every export in a ctors/dtors pair ("command" semantics), which
/// would re-initialize C++ globals on each call into the module.
pub fn init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| unsafe { __wasm_call_ctors() });
}

#[repr(C)]
struct Ciovec {
    buf: *const u8,
    buf_len: usize,
}

type Errno = i32;
const ERRNO_SUCCESS: Errno = 0;
const ERRNO_BADF: Errno = 8;
const ERRNO_NOSYS: Errno = 52;

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_environ_sizes_get(
    count: *mut usize,
    buf_size: *mut usize,
) -> Errno {
    unsafe {
        *count = 0;
        *buf_size = 0;
    }
    ERRNO_SUCCESS
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_environ_get(
    _environ: *mut *mut u8,
    _environ_buf: *mut u8,
) -> Errno {
    ERRNO_SUCCESS
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_clock_time_get(
    _id: i32,
    _precision: u64,
    time: *mut u64,
) -> Errno {
    // No clock source without a JS import; PROJ's coordinate math does not
    // depend on wall-clock time.
    unsafe { *time = 0 };
    ERRNO_SUCCESS
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_close(_fd: i32) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_fdstat_get(
    _fd: i32,
    _stat: *mut c_void,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_fdstat_set_flags(
    _fd: i32,
    _flags: i32,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_prestat_get(
    _fd: i32,
    _prestat: *mut c_void,
) -> Errno {
    // EBADF on the first probe tells wasi-libc there are no preopened dirs.
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_prestat_dir_name(
    _fd: i32,
    _path: *mut u8,
    _path_len: usize,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_filestat_get(
    _fd: i32,
    _stat: *mut c_void,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_filestat_set_size(
    _fd: i32,
    _size: u64,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_read(
    _fd: i32,
    _iovs: *const Ciovec,
    _iovs_len: usize,
    _nread: *mut usize,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_seek(
    _fd: i32,
    _offset: i64,
    _whence: i32,
    _new_offset: *mut u64,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_sync(_fd: i32) -> Errno {
    ERRNO_BADF
}

/// stdout/stderr are accepted and discarded; there are no other descriptors.
#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_fd_write(
    fd: i32,
    iovs: *const Ciovec,
    iovs_len: usize,
    nwritten: *mut usize,
) -> Errno {
    if fd != 1 && fd != 2 {
        return ERRNO_BADF;
    }
    let iovs = unsafe { core::slice::from_raw_parts(iovs, iovs_len) };
    unsafe { *nwritten = iovs.iter().map(|v| v.buf_len).sum() };
    ERRNO_SUCCESS
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_create_directory(
    _fd: i32,
    _path: *const u8,
    _path_len: usize,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_filestat_get(
    _fd: i32,
    _flags: i32,
    _path: *const u8,
    _path_len: usize,
    _stat: *mut c_void,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_filestat_set_times(
    _fd: i32,
    _flags: i32,
    _path: *const u8,
    _path_len: usize,
    _atim: u64,
    _mtim: u64,
    _fst_flags: i32,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_open(
    _fd: i32,
    _dirflags: i32,
    _path: *const u8,
    _path_len: usize,
    _oflags: i32,
    _rights_base: u64,
    _rights_inheriting: u64,
    _fdflags: i32,
    _opened_fd: *mut i32,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_readlink(
    _fd: i32,
    _path: *const u8,
    _path_len: usize,
    _buf: *mut u8,
    _buf_len: usize,
    _used: *mut usize,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_remove_directory(
    _fd: i32,
    _path: *const u8,
    _path_len: usize,
) -> Errno {
    ERRNO_BADF
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_path_unlink_file(
    _fd: i32,
    _path: *const u8,
    _path_len: usize,
) -> Errno {
    ERRNO_BADF
}

/// Only reachable through `sleep`-style calls, which cannot block here.
#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_poll_oneoff(
    _in: *const c_void,
    _out: *mut c_void,
    _nsubscriptions: usize,
    _nevents: *mut usize,
) -> Errno {
    ERRNO_NOSYS
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __imported_wasi_snapshot_preview1_proc_exit(_code: i32) -> ! {
    core::arch::wasm32::unreachable()
}

/// PROJ registers fork handlers for its SQLite handles. wasi-libc has no
/// `fork`, hence no `pthread_atfork`; accepting and ignoring the handlers is
/// correct because they can never fire.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_atfork(
    _prepare: Option<unsafe extern "C" fn()>,
    _parent: Option<unsafe extern "C" fn()>,
    _child: Option<unsafe extern "C" fn()>,
) -> i32 {
    0
}
