//! Linux x86-64 helper. Only the helper loads the private PDFium ABI.
//! Each process owns a single document, page and bitmap until process exit.
mod protocol;
use protocol::*;
use std::{
    ffi::{c_int, c_void},
    io::{self, Read, Write},
    ptr,
};
type Handle = *mut c_void;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn confine() -> io::Result<()> {
    use libc::*;
    // Classic BPF on seccomp_data. Reject foreign ABIs, then allow only
    // memory management, clock, synchronization, stdio and process exit.
    let ins = |code, k, jt, jf| sock_filter { code, k, jt, jf };
    let mut filter = vec![
        ins(0x20, 4, 0, 0),
        ins(0x15, 0xc000003e, 1, 0),
        ins(6, SECCOMP_RET_KILL_PROCESS, 0, 0),
        ins(0x20, 0, 0, 0),
    ];
    for n in [
        SYS_read,
        SYS_write,
        SYS_writev,
        SYS_close,
        SYS_fstat,
        SYS_lseek,
        SYS_brk,
        SYS_mmap,
        SYS_mremap,
        SYS_mprotect,
        SYS_madvise,
        SYS_munmap,
        SYS_futex,
        SYS_clock_gettime,
        SYS_gettimeofday,
        SYS_getrandom,
        SYS_getpid,
        SYS_gettid,
        SYS_sched_yield,
        SYS_rt_sigreturn,
        SYS_rt_sigprocmask,
        SYS_exit,
        SYS_exit_group,
    ] {
        filter.push(ins(0x15, n as u32, 0, 1));
        filter.push(ins(6, SECCOMP_RET_ALLOW, 0, 0));
    }
    filter.push(ins(6, SECCOMP_RET_ERRNO | EPERM as u32, 0, 0));
    let program = sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: single-threaded child. The kernel copies the filter during prctl.
    unsafe {
        alarm(12);
        for (resource, n) in [
            (RLIMIT_AS, 512 * 1024 * 1024),
            (RLIMIT_CPU, 6),
            (RLIMIT_CORE, 0),
        ] {
            if setrlimit(
                resource,
                &rlimit {
                    rlim_cur: n,
                    rlim_max: n,
                },
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        if syscall(SYS_close_range, 3u32, u32::MAX, 0) != 0
            || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
            || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program, 0, 0) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn confine() -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args()
        .skip(1)
        .map(|s| s.parse::<u32>())
        .collect::<Result<Vec<_>, _>>()?;
    let &[index, w, h] = args.as_slice() else {
        return Err("arguments".into());
    };
    if !(1..=MAX_EDGE).contains(&w) || !(1..=MAX_EDGE).contains(&h) {
        return Err("viewport".into());
    }
    let library = std::env::current_exe()?.with_file_name("libpdfium.so");
    // SAFETY: symbols and calling conventions match the pinned Linux PDFium
    // fpdfview.h. The input bytes and pixel allocation outlive their handles.
    unsafe {
        let lib = libloading::Library::new(library)?;
        macro_rules! api{($name:ident,$($ty:tt)*)=>{*lib.get::<unsafe extern "C" fn $($ty)*>(stringify!($name).as_bytes())?};}
        let init = api!(FPDF_InitLibrary, ());
        let load = api!(FPDF_LoadMemDocument64,(*const u8,usize,*const i8) -> Handle);
        let count = api!(FPDF_GetPageCount,(Handle)->c_int);
        let open = api!(FPDF_LoadPage,(Handle,c_int)->Handle);
        let width = api!(FPDF_GetPageWidthF,(Handle)->f32);
        let height = api!(FPDF_GetPageHeightF,(Handle)->f32);
        let bitmap = api!(FPDFBitmap_CreateEx,(c_int,c_int,c_int,*mut u8,c_int)->Handle);
        let paint = api!(
            FPDF_RenderPageBitmap,
            (Handle, Handle, c_int, c_int, c_int, c_int, c_int, c_int)
        );
        let destroy = api!(FPDFBitmap_Destroy, (Handle));
        let close = api!(FPDF_ClosePage, (Handle));
        let finish = api!(FPDF_CloseDocument, (Handle));
        let shutdown = api!(FPDF_DestroyLibrary, ());
        confine()?;
        let mut bytes = Vec::new();
        io::stdin()
            .lock()
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_FILE {
            return Err("size".into());
        }
        init();
        let doc = load(bytes.as_ptr(), bytes.len(), ptr::null());
        if doc.is_null() {
            return Err("document".into());
        }
        let pages = count(doc);
        if pages <= 0 || index >= pages as u32 {
            return Err("page".into());
        }
        let page = open(doc, index as i32);
        if page.is_null() {
            return Err("page".into());
        }
        let (pw, ph) = (width(page), height(page));
        if !pw.is_finite() || !ph.is_finite() || pw <= 0. || ph <= 0. {
            return Err("geometry".into());
        }
        let scale = (w as f32 / pw).min(h as f32 / ph);
        let x = ((pw * scale).round() as u32).clamp(1, w);
        let y = ((ph * scale).round() as u32).clamp(1, h);
        let mut pixels = vec![255u8; size(x, y)?];
        let bmp = bitmap(x as i32, y as i32, 4, pixels.as_mut_ptr(), (x * 4) as i32);
        if bmp.is_null() {
            return Err("bitmap".into());
        }
        paint(bmp, page, 0, 0, x as i32, y as i32, 0, 1);
        destroy(bmp);
        close(page);
        finish(doc);
        shutdown();
        let mut out = io::stdout().lock();
        for n in [pages as u32, x, y] {
            out.write_all(&n.to_le_bytes())?;
        }
        out.write_all(&pixels)?;
        out.flush()?;
    }
    Ok(())
}
