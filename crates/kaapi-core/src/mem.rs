//! Give freed memory back to the operating system.
//!
//! A transcription briefly needs 50–150 MB of scratch space. Rust frees it straight away, but the system
//! allocator keeps those pages "just in case", so the process still *looks* that big in Activity Monitor / Task
//! Manager long after it went idle (measured: 114 MB resident after an 11 s clip, 24 MB after this call). Calling
//! [`release_free_memory`] after the work returns them. It only touches memory that is already free, costs well
//! under a millisecond, and is a no-op where the platform has no such call.

/// Return free heap pages to the OS. Safe to call at any time, from any thread.
pub fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's malloc_trim only releases memory the allocator already considers free.
        unsafe {
            malloc_trim(0);
        }
    }
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut core::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means "all zones"; goal 0 means "as much as possible". Only free pages are released.
        unsafe {
            malloc_zone_pressure_relief(core::ptr::null_mut(), 0);
        }
    }
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn GetProcessHeap() -> *mut core::ffi::c_void;
            fn HeapCompact(heap: *mut core::ffi::c_void, flags: u32) -> usize;
        }
        // SAFETY: Rust's allocator on Windows is the process heap; HeapCompact coalesces and decommits free blocks.
        unsafe {
            HeapCompact(GetProcessHeap(), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn can_be_called_repeatedly() {
        let v: Vec<Vec<u8>> = (0..64).map(|_| vec![1u8; 256 * 1024]).collect();
        drop(v);
        super::release_free_memory();
        super::release_free_memory();
    }
}
