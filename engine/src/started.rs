//! Whether this is the first time that ATLAS runs since the computer was started. The map's opening plays then, and not each time that
//! ATLAS is opened (Joey, Dec 31, 2026: "a bit annoying each time").
//!
//! Only Windows is asked here. The Mac, the iPhone and the iPad know it by the number of the start (`kern.bootsessionuuid`), in Swift.

/// True once after each start of the computer, for each `program` (`local.atlas.desktop`). Asking is what counts: it is asked once in each
/// run. Sleep is no start, nor is an update that opens ATLAS anew. When it can't be known it is false.
#[must_use]
pub fn first(program: &str) -> bool {
    system::first(program)
}

/// On Windows a key in the registry that is kept in memory only. It is gone when the listener is signed out, and so after every shutdown,
/// also after a quick one that keeps Windows itself as it was: by the time since Windows was started, that one would be none.
/// It is tried in Wine (tools/wine/walk.py).
#[cfg(target_os = "windows")]
mod system {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[link(name = "advapi32")]
    unsafe extern "system" {
        #[allow(clippy::too_many_arguments)]
        fn RegCreateKeyExW(under: *mut c_void, name: *const u16, zero: u32, class: *const u16, how: u32, may: u32, security: *const c_void, key: *mut *mut c_void, came: *mut u32) -> i32;
        fn RegCloseKey(key: *mut c_void) -> i32;
    }

    /// HKEY_CURRENT_USER, REG_OPTION_VOLATILE, KEY_QUERY_VALUE and REG_CREATED_NEW_KEY.
    const MINE: isize = 0x8000_0001_u32.cast_signed() as isize;
    const IN_MEMORY: u32 = 1;
    const LOOK: u32 = 1;
    const NEW: u32 = 1;

    pub fn first(program: &str) -> bool {
        let name: Vec<u16> = format!("Software\\ATLAS started\\{program}").encode_utf16().chain([0]).collect();
        let (mut key, mut came) = (null_mut(), 0);
        let error = unsafe { RegCreateKeyExW(MINE as *mut c_void, name.as_ptr(), 0, null(), IN_MEMORY, LOOK, null(), &raw mut key, &raw mut came) };
        if error != 0 {
            eprintln!("Windows would not say whether ATLAS ran before since the start (error {error}).");
            return false;
        }
        unsafe { RegCloseKey(key) };
        came == NEW
    }
}

#[cfg(not(target_os = "windows"))]
mod system {
    pub fn first(_: &str) -> bool {
        false
    }
}
