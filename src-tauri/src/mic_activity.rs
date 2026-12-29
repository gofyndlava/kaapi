//! Which apps are capturing the microphone right now, for call detection (as in Hex). Only the list of apps is
//! read, never audio, and it needs no permission.
//!
//! * macOS 14.2+: Core Audio's process objects (`kAudioHardwarePropertyProcessObjectList`), each with its bundle
//!   id and whether it is running input. Older macOS: nothing is detected.
//! * Linux: PipeWire's running capture streams, from `pw-dump`.
//! * Windows: not yet (record from the Meetings page or the tray).

/// Ids (macOS bundle ids, or executables on Linux) of the apps using the microphone, Kaapi excluded.
pub fn holders() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        mac::holders()
    }
    #[cfg(target_os = "linux")]
    {
        linux::holders()
    }
    #[cfg(target_os = "windows")]
    {
        Vec::new()
    }
}

/// Whether this platform can tell who uses the microphone.
pub fn supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(id: u32, addr: *const Address, qsize: u32, qdata: *const c_void, size: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(id: u32, addr: *const Address, qsize: u32, qdata: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringGetCString(s: *const c_void, buf: *mut u8, size: isize, encoding: u32) -> u8;
        fn CFRelease(p: *const c_void);
    }

    // Values from CoreAudio/AudioHardware.h (checked against objc2-core-audio 0.3.2).
    const SYSTEM_OBJECT: u32 = 1;
    const SCOPE_GLOBAL: u32 = 0x676c_6f62; // 'glob'
    const ELEMENT_MAIN: u32 = 0;
    const PROCESS_OBJECT_LIST: u32 = 0x7072_7323; // 'prs#'  (macOS 14.2+)
    const PROCESS_PID: u32 = 0x7070_6964; // 'ppid'
    const PROCESS_BUNDLE_ID: u32 = 0x7062_6964; // 'pbid'
    const PROCESS_RUNNING_INPUT: u32 = 0x7069_7269; // 'piri'
    const UTF8: u32 = 0x0800_0100;

    fn addr(selector: u32) -> Address {
        Address { selector, scope: SCOPE_GLOBAL, element: ELEMENT_MAIN }
    }

    fn get_u32(obj: u32, selector: u32) -> Option<u32> {
        let a = addr(selector);
        let mut v: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: `v` is a valid u32 buffer of `size` bytes.
        let st = unsafe { AudioObjectGetPropertyData(obj, &a, 0, ptr::null(), &mut size, (&mut v as *mut u32).cast()) };
        (st == 0).then_some(v)
    }

    fn get_i32(obj: u32, selector: u32) -> Option<i32> {
        get_u32(obj, selector).map(|v| v as i32)
    }

    fn get_string(obj: u32, selector: u32) -> Option<String> {
        let a = addr(selector);
        let mut s: *const c_void = ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        // SAFETY: the property is a CFStringRef, which we own (Core Audio's "copy" rule) and release below.
        let st = unsafe { AudioObjectGetPropertyData(obj, &a, 0, ptr::null(), &mut size, (&mut s as *mut *const c_void).cast()) };
        if st != 0 || s.is_null() {
            return None;
        }
        let mut buf = [0u8; 512];
        // SAFETY: `buf` has room for 512 bytes including the terminating NUL.
        let ok = unsafe { CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) } != 0;
        // SAFETY: we own `s`.
        unsafe { CFRelease(s) };
        if !ok {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8(buf[..end].to_vec()).ok().filter(|s| !s.is_empty())
    }

    pub fn holders() -> Vec<String> {
        let a = addr(PROCESS_OBJECT_LIST);
        let mut size: u32 = 0;
        // SAFETY: plain size query on the system object.
        if unsafe { AudioObjectGetPropertyDataSize(SYSTEM_OBJECT, &a, 0, ptr::null(), &mut size) } != 0 || size == 0 {
            return Vec::new(); // macOS older than 14.2
        }
        let mut ids = vec![0u32; size as usize / std::mem::size_of::<u32>()];
        // SAFETY: `ids` holds `size` bytes.
        if unsafe { AudioObjectGetPropertyData(SYSTEM_OBJECT, &a, 0, ptr::null(), &mut size, ids.as_mut_ptr().cast()) } != 0 {
            return Vec::new();
        }
        ids.truncate(size as usize / std::mem::size_of::<u32>());
        let own = std::process::id() as i32;
        let mut out = Vec::new();
        for obj in ids {
            if get_u32(obj, PROCESS_RUNNING_INPUT) != Some(1) {
                continue;
            }
            if get_i32(obj, PROCESS_PID) == Some(own) {
                continue;
            }
            if let Some(b) = get_string(obj, PROCESS_BUNDLE_ID) {
                if !out.contains(&b) {
                    out.push(b);
                }
            }
        }
        out
    }
}

#[cfg(target_os = "linux")]
mod linux {
    pub fn holders() -> Vec<String> {
        match std::process::Command::new("pw-dump").stderr(std::process::Stdio::null()).output() {
            Ok(o) if o.status.success() => kaapi_core::calls::parse_pw_dump(&String::from_utf8_lossy(&o.stdout)),
            _ => Vec::new(),
        }
    }
}
