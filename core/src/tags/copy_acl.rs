//! Create the empty part with the source DACL. Tightening access after open
//! would leave any handles obtained in the meantime usable for the whole copy.
use std::fs::File;
use std::io;
use std::os::windows::{
    ffi::OsStrExt,
    io::{AsRawHandle, FromRawHandle, RawHandle},
};
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::INVALID_HANDLE_VALUE,
    Storage::FileSystem::{
        CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        FILE_SHARE_DELETE, FILE_SHARE_READ,
    },
};

// The core's windows-sys build omits Win32_Security.
#[repr(C)]
struct SecurityAttributes {
    size: u32,
    descriptor: *mut u32,
    inherit_handle: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        path: *const u16,
        access: u32,
        sharing: u32,
        security: *const SecurityAttributes,
        disposition: u32,
        flags: u32,
        template: RawHandle,
    ) -> RawHandle;
}

#[link(name = "advapi32")]
extern "system" {
    fn GetKernelObjectSecurity(
        handle: RawHandle,
        info: u32,
        descriptor: *mut u32,
        size: u32,
        needed: *mut u32,
    ) -> i32;
}

const DACL_SECURITY_INFORMATION: u32 = 4;
const SE_DACL_PROTECTED: u16 = 0x1000;

// SECURITY_DESCRIPTOR_RELATIVE starts with revision, reserved, and
// two control bytes. Only the DACL is requested, so the remaining words
// contain its offset and data, independent of owner and audit information.
fn descriptor(file: &File) -> io::Result<Vec<u32>> {
    // An ACL has a 16-bit byte length, plus the five-word descriptor header.
    let mut words = vec![0u32; 16384 + 5];
    let mut needed = 0;
    // SAFETY: the live file and aligned, writable buffer span the call.
    if unsafe {
        GetKernelObjectSecurity(
            file.as_raw_handle(),
            DACL_SECURITY_INFORMATION,
            words.as_mut_ptr(),
            std::mem::size_of_val(words.as_slice()) as u32,
            &mut needed,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    words.truncate((needed as usize).div_ceil(4));
    Ok(words)
}

pub(super) fn create(source: &File, part: &Path) -> io::Result<File> {
    let mut name: Vec<_> = part.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    name.push(0);
    let mut sd = descriptor(source)?;
    let protected = u32::from(SE_DACL_PROTECTED) << 16;
    sd[0] |= protected;
    let attributes = SecurityAttributes {
        size: std::mem::size_of::<SecurityAttributes>() as u32,
        descriptor: sd.as_mut_ptr(),
        inherit_handle: 0,
    };
    // SAFETY: name is NUL terminated and both attributes and the self-relative
    // descriptor returned by Windows remain live until CreateFileW returns.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            FILE_GENERIC_READ | FILE_GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateFileW returned a new handle owned solely by this File.
    let file = unsafe { File::from_raw_handle(handle) };
    // Filesystems can ignore the supplied descriptor. Check before writing
    // any bytes, allowing Windows to change inheritance bookkeeping only.
    let result = descriptor(&file).and_then(|actual| {
        if actual[0] & protected == 0 || actual[1..] != sd[1..] {
            return Err(io::Error::other(
                "Cannot preserve the recording's access rules.",
            ));
        }
        Ok(())
    });
    if let Err(error) = result {
        if super::owns_part(part, &file) {
            let _ = std::fs::remove_file(part);
        }
        return Err(error);
    }
    Ok(file)
}
