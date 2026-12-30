//! Synchronous, non-inheritable handles. No path is rebuilt
//! from a handle for use in another filesystem operation.

use super::{Entry, Failure, Identity, Result, security};
use std::{
  fs::{File, OpenOptions},
  mem::{offset_of, size_of, size_of_val},
  os::windows::{
    fs::OpenOptionsExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
  },
  ptr::null_mut,
};
use windows_sys::{
  Wdk::{
    Foundation::OBJECT_ATTRIBUTES,
    Storage::FileSystem::{
      FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NAMES_INFORMATION,
      FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_IF,
      FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT,
      FILE_WRITE_THROUGH, FileFsDeviceInformation,
      FileFsFullSizeInformation, FileNamesInformation,
      NtCreateFile, NtQueryDirectoryFile,
      NtQueryVolumeInformationFile,
    },
    System::SystemServices::{
      FILE_FS_DEVICE_INFORMATION,
      FILE_FS_FULL_SIZE_INFORMATION, FILE_REMOTE_DEVICE,
    },
  },
  Win32::{
    Foundation::{
      HANDLE, INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE,
      OBJ_DONT_REPARSE, STATUS_DISK_FULL, STATUS_NO_MORE_FILES,
      STATUS_OBJECT_NAME_NOT_FOUND, STATUS_QUOTA_EXCEEDED,
      STATUS_SUCCESS, UNICODE_STRING,
    },
    Security::SECURITY_DESCRIPTOR,
    Storage::FileSystem::*,
    System::{
      IO::IO_STATUS_BLOCK,
      SystemServices::{
        FILE_PERSISTENT_ACLS, FILE_SUPPORTS_HARD_LINKS,
      },
      WindowsProgramming::{
        DRIVE_FIXED, FILE_CREATED, FILE_OPENED,
      },
    },
  },
};

const SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;
const META: u32 =
  SYNCHRONIZE | READ_CONTROL | FILE_READ_ATTRIBUTES;
const SEARCH: u32 = META | FILE_TRAVERSE;
const DIRECTORY: u32 =
  FILE_GENERIC_WRITE | FILE_LIST_DIRECTORY | FILE_TRAVERSE;
const FLAGS: u32 =
  FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;

// SAFETY: the caller transfers a fresh, successful kernel
// handle. No other code may close it after this call.
pub(super) unsafe fn own(
  handle: HANDLE,
) -> Result<OwnedHandle> {
  if handle.is_null() || handle == INVALID_HANDLE_VALUE {
    return Err(Failure::Io);
  }
  // SAFETY: ownership is transferred by the caller.
  Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

pub(super) fn volume(drive: u8) -> Result<File> {
  if !drive.is_ascii_alphabetic() {
    return Err(Failure::Invalid);
  }
  let path = [drive as u16, b':' as u16, b'\\' as u16, 0];
  // SAFETY: the drive root is NUL terminated.
  if unsafe { GetDriveTypeW(path.as_ptr()) } != DRIVE_FIXED {
    return Err(Failure::Io);
  }
  let root = OpenOptions::new()
    .access_mode(SEARCH)
    .share_mode(SHARE)
    .custom_flags(FLAGS)
    .open(format!("{}:\\", char::from(drive)))?;
  check(&root, true)?;
  // A substituted drive can point into an arbitrary subtree.
  if normalized(&root)? != [b'\\' as u16] {
    return Err(Failure::Io);
  }
  let mut fs = [0u16; 16];
  let mut flags = 0;
  let required =
    FILE_PERSISTENT_ACLS | FILE_SUPPORTS_HARD_LINKS;
  // SAFETY: the output buffer is measured in UTF-16 units.
  if unsafe {
    GetVolumeInformationByHandleW(
      root.as_raw_handle(),
      null_mut(),
      0,
      null_mut(),
      null_mut(),
      &mut flags,
      fs.as_mut_ptr(),
      fs.len() as u32,
    )
  } == 0
    || flags & required != required
    || !fs.starts_with(&[
      b'N' as u16,
      b'T' as u16,
      b'F' as u16,
      b'S' as u16,
      0,
    ])
  {
    return Err(Failure::Io);
  }
  let mut device = FILE_FS_DEVICE_INFORMATION::default();
  let mut io = IO_STATUS_BLOCK::default();
  // SAFETY: synchronous root handle and typed output for
  // FileFsDeviceInformation, valid through completion.
  if unsafe {
    NtQueryVolumeInformationFile(
      root.as_raw_handle(),
      &mut io,
      (&mut device as *mut FILE_FS_DEVICE_INFORMATION).cast(),
      size_of_val(&device) as u32,
      FileFsDeviceInformation,
    )
  } != STATUS_SUCCESS
    || io.Information != size_of_val(&device)
    || device.DeviceType != FILE_DEVICE_DISK
    || device.Characteristics & FILE_REMOTE_DEVICE != 0
  {
    return Err(Failure::Io);
  }
  Ok(root)
}

pub(super) fn check_space(dir: &File) -> Result<()> {
  let mut space = FILE_FS_FULL_SIZE_INFORMATION::default();
  let mut io = IO_STATUS_BLOCK::default();
  // SAFETY: the buffer matches the information class. The
  // directory is synchronous and remains open throughout.
  if unsafe {
    NtQueryVolumeInformationFile(
      dir.as_raw_handle(),
      &mut io,
      (&mut space as *mut FILE_FS_FULL_SIZE_INFORMATION).cast(),
      size_of_val(&space) as u32,
      FileFsFullSizeInformation,
    )
  } != STATUS_SUCCESS
    || io.Information != size_of_val(&space)
    || space.TotalAllocationUnits <= 0
    || space.SectorsPerAllocationUnit == 0
    || space.BytesPerSector == 0
  {
    return Err(Failure::Io);
  }
  if space.CallerAvailableAllocationUnits <= 0
    || space.ActualAvailableAllocationUnits <= 0
  {
    return Err(Failure::Capacity);
  }
  Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Access {
  Traverse,
  Directory,
  CreateDirectory,
  Metadata,
  Read,
  Append,
  Create,
  Change,
  Lock,
}

pub(super) fn open(
  parent: &File,
  name: &[u16],
  access: Access,
) -> Result<Option<File>> {
  let (rights, share, disposition) = match access {
    Access::Traverse => (SEARCH, SHARE, FILE_OPEN),
    Access::Directory => (DIRECTORY, SHARE, FILE_OPEN),
    Access::CreateDirectory => (DIRECTORY, SHARE, FILE_OPEN_IF),
    Access::Metadata => (META, SHARE, FILE_OPEN),
    Access::Read => (FILE_GENERIC_READ, SHARE, FILE_OPEN),
    // FILE_APPEND_DATA without FILE_WRITE_DATA forces each
    // write to EOF, even if the caller seeks the handle.
    Access::Append => {
      (META | FILE_APPEND_DATA, FILE_SHARE_READ, FILE_OPEN)
    }
    Access::Create => {
      (META | FILE_APPEND_DATA, FILE_SHARE_READ, FILE_CREATE)
    }
    Access::Change => {
      (META | DELETE, FILE_SHARE_READ, FILE_OPEN)
    }
    Access::Lock => (
      FILE_GENERIC_READ | FILE_GENERIC_WRITE,
      SHARE,
      FILE_OPEN_IF,
    ),
  };
  let dir = matches!(
    access,
    Access::Traverse
      | Access::Directory
      | Access::CreateDirectory
  );
  let mut options =
    FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT;
  options |= if dir {
    FILE_DIRECTORY_FILE
  } else {
    FILE_NON_DIRECTORY_FILE
  };
  // NTFS also flushes metadata affected by write-through
  // requests, including renames. Use it for namespace
  // changes, not for the ordinary buffered append path.
  if matches!(
    access,
    Access::Directory
      | Access::CreateDirectory
      | Access::Create
      | Access::Change
      | Access::Lock
  ) {
    options |= FILE_WRITE_THROUGH;
  }
  let length = u16::try_from(size_of_val(name))
    .map_err(|_| Failure::Invalid)?;
  let name_string = UNICODE_STRING {
    Buffer: name.as_ptr().cast_mut(),
    Length: length,
    MaximumLength: length,
  };
  let mut attributes = OBJECT_ATTRIBUTES {
    Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
    RootDirectory: parent.as_raw_handle(),
    ObjectName: &name_string,
    Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
    ..Default::default()
  };
  let mut call = |descriptor: *const SECURITY_DESCRIPTOR| {
    attributes.SecurityDescriptor = descriptor;
    let mut handle = null_mut();
    let mut io = IO_STATUS_BLOCK::default();
    // SAFETY: the parent, counted component and optional SD
    // stay live through the synchronous call. No EA or
    // allocation buffer is supplied. No OBJ_INHERIT.
    let status = unsafe {
      NtCreateFile(
        &mut handle,
        rights,
        &attributes,
        &mut io,
        std::ptr::null(),
        FILE_ATTRIBUTE_NORMAL,
        share,
        disposition,
        options,
        std::ptr::null(),
        0,
      )
    };
    if access == Access::Metadata
      && status == STATUS_OBJECT_NAME_NOT_FOUND
    {
      return Ok(None);
    }
    if matches!(
      status,
      STATUS_DISK_FULL | STATUS_QUOTA_EXCEEDED
    ) {
      return Err(Failure::Capacity);
    }
    if status != STATUS_SUCCESS {
      return Err(Failure::Io);
    }
    // SAFETY: NtCreateFile returned a new handle on success.
    let file = File::from(unsafe { own(handle)? });
    if !matches!(
      io.Information as u32,
      FILE_OPENED | FILE_CREATED
    ) || (disposition == FILE_CREATE
      && io.Information != FILE_CREATED as usize)
    {
      return Err(Failure::Io);
    }
    check(&file, dir)?;
    let path = normalized(&file)?;
    // Reject an 8.3 alias or a case-folded match to a
    // different spelling before using the handle.
    let leaf = path
      .rsplit(|c| *c == b'\\' as u16)
      .next()
      .ok_or(Failure::Io)?;
    if leaf != name
      && (!dir
        || !String::from_utf16(leaf)
          .map_err(|_| Failure::Io)?
          .eq_ignore_ascii_case(
            &String::from_utf16(name)
              .map_err(|_| Failure::Invalid)?,
          ))
    {
      return Err(Failure::Io);
    }
    Ok(Some(file))
  };
  if disposition == FILE_OPEN {
    call(std::ptr::null())
  } else {
    security::create(dir, call)
  }
}

fn normalized(file: &File) -> Result<Vec<u16>> {
  let mut path = vec![0u16; 512];
  loop {
    // SAFETY: the handle is live and the output buffer
    // contains the given number of UTF-16 units.
    let len = unsafe {
      GetFinalPathNameByHandleW(
        file.as_raw_handle(),
        path.as_mut_ptr(),
        path.len() as u32,
        FILE_NAME_NORMALIZED | VOLUME_NAME_NONE,
      )
    } as usize;
    if len == 0 || len > 32768 {
      return Err(Failure::Io);
    }
    if len < path.len() {
      path.truncate(len);
      return Ok(path);
    }
    path.resize(len + 1, 0);
  }
}

pub(super) fn check(file: &File, dir: bool) -> Result<Entry> {
  let handle = file.as_raw_handle();
  let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
  let mut standard = FILE_STANDARD_INFO::default();
  let mut id = FILE_ID_INFO::default();
  let mut casing = FILE_CASE_SENSITIVE_INFO::default();
  // SAFETY: each class has its corresponding initialized
  // output structure. The handle remains borrowed throughout.
  if unsafe {
    GetFileType(handle) != FILE_TYPE_DISK
      || GetFileInformationByHandleEx(
        handle,
        FileAttributeTagInfo,
        (&mut tag as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
        size_of_val(&tag) as u32,
      ) == 0
      || GetFileInformationByHandleEx(
        handle,
        FileStandardInfo,
        (&mut standard as *mut FILE_STANDARD_INFO).cast(),
        size_of_val(&standard) as u32,
      ) == 0
      || GetFileInformationByHandleEx(
        handle,
        FileIdInfo,
        (&mut id as *mut FILE_ID_INFO).cast(),
        size_of_val(&id) as u32,
      ) == 0
      || (dir
        && GetFileInformationByHandleEx(
          handle,
          FileCaseSensitiveInfo,
          (&mut casing as *mut FILE_CASE_SENSITIVE_INFO).cast(),
          size_of_val(&casing) as u32,
        ) == 0)
  } {
    return Err(Failure::Io);
  }
  let attrs = tag.FileAttributes;
  let forbidden = FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_DEVICE
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_TEMPORARY;
  if attrs & forbidden != 0
    || tag.ReparseTag != 0
    || casing.Flags != 0
    || (attrs & FILE_ATTRIBUTE_DIRECTORY != 0) != dir
    || standard.Directory != dir
    || standard.DeletePending
    || (!dir
      && (standard.NumberOfLinks != 1
        || attrs & FILE_ATTRIBUTE_READONLY != 0))
  {
    return Err(Failure::Io);
  }
  // NTFS uses a 64-bit file reference including its sequence
  // number. Never truncate an unfamiliar identifier.
  let raw = u128::from_le_bytes(id.FileId.Identifier);
  let inode = u64::try_from(raw).map_err(|_| Failure::Io)?;
  if inode == 0 || id.VolumeSerialNumber == 0 {
    return Err(Failure::Io);
  }
  Ok(Entry {
    id: Identity {
      dev: id.VolumeSerialNumber,
      inode,
    },
    len: standard
      .EndOfFile
      .try_into()
      .map_err(|_| Failure::Io)?,
  })
}

// The SDK declares a variable-sized trailing UTF-16 array.
// Use an aligned, initialized buffer for one NTFS name.
#[repr(C, align(8))]
struct Name {
  next: u32,
  index: u32,
  length: u32,
  units: [u16; 255],
}

const _: () = assert!(
  offset_of!(Name, units)
    == offset_of!(FILE_NAMES_INFORMATION, FileName)
    && offset_of!(Name, length)
      == offset_of!(FILE_NAMES_INFORMATION, FileNameLength)
);

pub(super) fn names(dir: &File) -> Result<Vec<String>> {
  // SAFETY: ReOpenFile borrows the pinned directory and
  // returns a separate handle with its own enumeration cursor.
  let handle = unsafe {
    ReOpenFile(
      dir.as_raw_handle(),
      FILE_LIST_DIRECTORY | META,
      SHARE,
      FLAGS,
    )
  };
  // SAFETY: a successful ReOpenFile transfers ownership.
  let scan = File::from(unsafe { own(handle)? });
  if check(&scan, true)?.id != check(dir, true)?.id {
    return Err(Failure::Io);
  }
  let mut names = Vec::new();
  let mut first = true;
  loop {
    let mut name = Name {
      next: 0,
      index: 0,
      length: 0,
      units: [0; 255],
    };
    let mut io = IO_STATUS_BLOCK::default();
    // SAFETY: a synchronous directory handle, no APC, no
    // filter, and room for one complete FILE_NAMES_INFORMATION.
    let status = unsafe {
      NtQueryDirectoryFile(
        scan.as_raw_handle(),
        null_mut(),
        None,
        std::ptr::null(),
        &mut io,
        (&mut name as *mut Name).cast(),
        size_of_val(&name) as u32,
        FileNamesInformation,
        true,
        std::ptr::null(),
        first,
      )
    };
    if status == STATUS_NO_MORE_FILES {
      return Ok(names);
    }
    first = false;
    let bytes = name.length as usize;
    if status != STATUS_SUCCESS
      || name.next != 0
      || bytes == 0
      || !bytes.is_multiple_of(2)
      || bytes > size_of_val(&name.units)
      || io.Information < offset_of!(Name, units) + bytes
      || io.Information > size_of_val(&name)
    {
      return Err(Failure::Io);
    }
    let value = String::from_utf16(&name.units[..bytes / 2])
      .map_err(|_| Failure::Invalid)?;
    if !matches!(value.as_str(), "." | "..") {
      names.push(value);
    }
  }
}

#[repr(C)]
struct Rename {
  flags: u32,
  root: HANDLE,
  bytes: u32,
  name: [u16; 255],
}

const _: () = assert!(
  offset_of!(Rename, root)
    == offset_of!(FILE_RENAME_INFO, RootDirectory)
    && offset_of!(Rename, bytes)
      == offset_of!(FILE_RENAME_INFO, FileNameLength)
    && offset_of!(Rename, name)
      == offset_of!(FILE_RENAME_INFO, FileName)
);

pub(super) fn rename(
  file: &File,
  to: &[u16],
  replace: bool,
) -> Result<()> {
  // A simple name with a null RootDirectory means a rename
  // in the source handle's own directory.
  let mut info = Rename {
    flags: u32::from(replace),
    root: null_mut(),
    bytes: size_of_val(to) as u32,
    name: [0; 255],
  };
  info
    .name
    .get_mut(..to.len())
    .ok_or(Failure::Invalid)?
    .copy_from_slice(to);
  // SAFETY: the initialized buffer has the FILE_RENAME_INFO
  // layout, and includes all counted units plus a trailing zero
  // for shorter names. The file has DELETE access.
  if unsafe {
    SetFileInformationByHandle(
      file.as_raw_handle(),
      FileRenameInfo,
      (&info as *const Rename).cast(),
      size_of_val(&info) as u32,
    )
  } == 0
  {
    return Err(Failure::Io);
  }
  Ok(())
}

pub(super) fn remove(file: &File) -> Result<()> {
  let info = FILE_DISPOSITION_INFO { DeleteFile: true };
  // SAFETY: the source is a verified, non-directory handle
  // opened with DELETE. The input matches FileDispositionInfo.
  if unsafe {
    SetFileInformationByHandle(
      file.as_raw_handle(),
      FileDispositionInfo,
      (&info as *const FILE_DISPOSITION_INFO).cast(),
      size_of_val(&info) as u32,
    )
  } == 0
  {
    return Err(Failure::Io);
  }
  Ok(())
}
