use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, OPEN_EXISTING, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows::Win32::System::IO::DeviceIoControl;

use crate::error::{AppError, AppResult};

const FSCTL_SET_REPARSE_POINT: u32 = 0x000900A4;
const FSCTL_GET_REPARSE_POINT: u32 = 0x000900A8;
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA0000003;

/// Create an NTFS junction at `link` pointing to `target`.
///
/// Both paths must be directories and on NTFS volumes. Junctions do not require
/// elevation. Returns `AppError::FsUnsupported` if the link path already exists.
pub fn create_junction(link: &Path, target: &Path) -> AppResult<()> {
    // The strategy layer removes the source and recreates it as an empty
    // directory before redirecting, so an existing *empty* link directory is
    // the expected case; only reject a non-empty one to avoid clobbering.
    if link.exists() {
        let is_empty = std::fs::read_dir(link)
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);
        if !is_empty {
            return Err(AppError::FsUnsupported(format!(
                "link path exists and is not empty: {}",
                link.display()
            )));
        }
    }
    if !target.is_dir() {
        return Err(AppError::FsUnsupported(format!(
            "junction target must be a directory: {}",
            target.display()
        )));
    }

    let target_abs = target.canonicalize()?;
    let print_name = format!("\\??\\{}", target_abs.display());
    let reparse_data = build_mount_point_reparse(&print_name);

    let link_w = wide(link);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(link_w.as_ptr()),
            0x40000000, // GENERIC_WRITE
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    };
    // The link directory must already exist as an empty dir before we attach the
    // reparse point. Caller is expected to create it; if missing we create it.
    if handle.is_err() {
        std::fs::create_dir_all(link)?;
        return attach_reparse(link, &reparse_data);
    }
    let handle = handle.map_err(|e| AppError::IoError(e.to_string()))?;
    let result = attach_reparse_handle(handle, &reparse_data);
    let _ = unsafe { CloseHandle(handle) };
    result
}

fn attach_reparse(link: &Path, data: &[u8]) -> AppResult<()> {
    let link_w = wide(link);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(link_w.as_ptr()),
            0x40000000,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(|e| AppError::IoError(e.to_string()))?;
    let result = attach_reparse_handle(handle, data);
    let _ = unsafe { CloseHandle(handle) };
    result
}

fn attach_reparse_handle(handle: HANDLE, data: &[u8]) -> AppResult<()> {
    let mut bytes_returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            FSCTL_SET_REPARSE_POINT,
            Some(data.as_ptr() as *const _),
            data.len() as u32,
            None,
            0,
            Some(&mut bytes_returned),
            None,
        )
    };
    if ok.is_err() {
        return Err(AppError::FsUnsupported(format!(
            "DeviceIoControl SET_REPARSE_POINT failed: {:?}",
            ok
        )));
    }
    Ok(())
}

/// Build a `REPARSE_DATA_BUFFER` for a mount point (junction).
fn build_mount_point_reparse(print_name: &str) -> Vec<u8> {
    let substitute_name = print_name;
    let sub_utf16: Vec<u16> = substitute_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let print_utf16: Vec<u16> = print_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let sub_len = (sub_utf16.len() * 2) as u16;
    let print_len = (print_utf16.len() * 2) as u16;

    // REPARSE_DATA_BUFFER header (mount point variant):
    //   DWORD ReparseTag;
    //   WORD  ReparseDataLength;
    //   WORD  Reserved;
    //   WORD  SubstituteNameOffset;
    //   WORD  SubstituteNameLength;
    //   WORD  PrintNameOffset;
    //   WORD  PrintNameLength;
    //   WCHAR PathBuffer[];
    let path_buffer_size = sub_utf16.len() * 2 + print_utf16.len() * 2;
    let data_length = (8 + path_buffer_size) as u16; // 4 WORDs + path buffer

    let mut buf = Vec::<u8>::with_capacity(8 + 8 + path_buffer_size);
    // Header
    buf.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf.extend_from_slice(&data_length.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    // MountPointReparseBuffer
    buf.extend_from_slice(&0u16.to_le_bytes()); // SubstituteNameOffset
    buf.extend_from_slice(&sub_len.to_le_bytes());
    buf.extend_from_slice(&(sub_len as u16).to_le_bytes()); // PrintNameOffset
    buf.extend_from_slice(&print_len.to_le_bytes());
    // PathBuffer
    for w in &sub_utf16 {
        buf.extend_from_slice(&w.to_le_bytes());
    }
    for w in &print_utf16 {
        buf.extend_from_slice(&w.to_le_bytes());
    }
    buf
}

/// Resolve a junction/symlink target. Returns `None` if the path is not a
/// reparse point.
pub fn resolve_reparse(path: &Path) -> AppResult<Option<String>> {
    let path_w = wide(path);
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path_w.as_ptr()),
            0x80000000, // GENERIC_READ
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(|e| AppError::IoError(e.to_string()))?;
    let mut buf = vec![0u8; 16384];
    let mut bytes_returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            FSCTL_GET_REPARSE_POINT,
            None,
            0,
            Some(buf.as_mut_ptr() as *mut _),
            buf.len() as u32,
            Some(&mut bytes_returned),
            None,
        )
    };
    let _ = unsafe { CloseHandle(handle) };
    if ok.is_err() {
        return Ok(None);
    }
    // Parse the print name from the buffer (mount point variant).
    if bytes_returned < 24 {
        return Ok(None);
    }
    let print_offset = u16::from_le_bytes([buf[20], buf[21]]) as usize;
    let print_len = u16::from_le_bytes([buf[22], buf[23]]) as usize;
    if print_offset + print_len > bytes_returned as usize {
        return Ok(None);
    }
    let mut name = Vec::with_capacity(print_len / 2);
    let start = 24 + print_offset;
    let mut i = start;
    while i + 1 < start + print_len {
        let w = u16::from_le_bytes([buf[i], buf[i + 1]]);
        if w == 0 {
            break;
        }
        name.push(w);
        i += 2;
    }
    Ok(Some(String::from_utf16_lossy(&name)))
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}