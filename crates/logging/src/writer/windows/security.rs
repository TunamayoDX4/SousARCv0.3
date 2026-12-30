//! Match the process user SID, not a login name or an
//! administrator group. No ACL repair on existing objects.

use super::{Failure, Result, native};
use std::{
  fs::File,
  mem::{offset_of, size_of, size_of_val},
  os::windows::io::AsRawHandle,
  ptr::null_mut,
  sync::OnceLock,
};
use windows_sys::Win32::{
  Foundation::{ERROR_SUCCESS, LocalFree},
  Security::{
    Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
    *,
  },
  Storage::FileSystem::{
    DELETE, FILE_ALL_ACCESS, FILE_GENERIC_READ,
    FILE_GENERIC_WRITE,
  },
  System::{
    SystemServices::{
      ACCESS_ALLOWED_ACE_TYPE, SECURITY_DESCRIPTOR_REVISION,
    },
    Threading::{GetCurrentProcess, OpenProcessToken},
  },
};

const WORDS: usize =
  SECURITY_MAX_SID_SIZE as usize / size_of::<u32>();
const PRIVATE_FILE: u32 =
  FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE;

#[repr(C)]
struct TokenBuffer {
  user: TOKEN_USER,
  sid: [u32; WORDS],
}

struct User([u32; WORDS]);

impl User {
  fn process() -> Result<&'static Self> {
    static USER: OnceLock<User> = OnceLock::new();
    if let Some(user) = USER.get() {
      return Ok(user);
    }
    let mut handle = null_mut();
    // SAFETY: the pseudo-handle is borrowed and the output
    // receives a new token handle with query access only.
    if unsafe {
      OpenProcessToken(
        GetCurrentProcess(),
        TOKEN_QUERY,
        &mut handle,
      )
    } == 0
    {
      return Err(Failure::Io);
    }
    // SAFETY: OpenProcessToken succeeded and transferred ownership.
    let token = unsafe { native::own(handle)? };
    let mut buffer = TokenBuffer {
      user: TOKEN_USER::default(),
      sid: [0; WORDS],
    };
    let mut len = 0;
    let mut user = Self([0; WORDS]);
    // SAFETY: the aligned buffer fits TOKEN_USER and the
    // largest SID. Copy the SID while its backing storage is
    // still live. The cached value has no borrowed pointers.
    if unsafe {
      GetTokenInformation(
        token.as_raw_handle(),
        TokenUser,
        (&mut buffer as *mut TokenBuffer).cast(),
        size_of_val(&buffer) as u32,
        &mut len,
      ) == 0
        || buffer.user.User.Sid.is_null()
        || IsValidSid(buffer.user.User.Sid) == 0
        || CopySid(
          SECURITY_MAX_SID_SIZE,
          user.0.as_mut_ptr().cast(),
          buffer.user.User.Sid,
        ) == 0
    } {
      return Err(Failure::Io);
    }
    Ok(USER.get_or_init(|| user))
  }

  fn sid(&self) -> PSID {
    self.0.as_ptr().cast_mut().cast()
  }
}

// GetSecurityInfo allocates the descriptor and its embedded
// owner and ACL together. Release it on all validation paths.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Drop for Descriptor {
  fn drop(&mut self) {
    // SAFETY: this is the sole owner of the LocalAlloc buffer.
    unsafe { LocalFree(self.0) };
  }
}

/// Returns whether this object terminates DACL inheritance.
pub(super) fn check(file: &File, dir: bool) -> Result<bool> {
  check_owner(file, dir, User::process()?)
}

fn check_owner(
  file: &File,
  dir: bool,
  user: &User,
) -> Result<bool> {
  let mut owner = null_mut();
  let mut acl = null_mut();
  let mut raw = null_mut();
  // SAFETY: the handle has READ_CONTROL. All requested
  // out-pointers are valid and the descriptor owns the results.
  if unsafe {
    GetSecurityInfo(
      file.as_raw_handle(),
      SE_FILE_OBJECT,
      OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
      &mut owner,
      null_mut(),
      &mut acl,
      null_mut(),
      &mut raw,
    )
  } != ERROR_SUCCESS
    || raw.is_null()
  {
    return Err(Failure::Io);
  }
  let descriptor = Descriptor(raw);
  let mut control = 0;
  let mut revision = 0;
  let mut ace = null_mut();
  // SAFETY: all subobjects are borrowed from descriptor.
  // Validate the ACL before reading the header and require
  // a single complete allow ACE before interpreting its SID.
  unsafe {
    if IsValidSecurityDescriptor(descriptor.0) == 0
      || GetSecurityDescriptorControl(
        descriptor.0,
        &mut control,
        &mut revision,
      ) == 0
      || owner.is_null()
      || IsValidSid(owner) == 0
      || EqualSid(owner, user.sid()) == 0
      || acl.is_null()
      || IsValidAcl(acl) == 0
      || (*acl).AceCount != 1
      || GetAce(acl, 0, &mut ace) == 0
      || ace.is_null()
    {
      return Err(Failure::Io);
    }
    let header = &*ace.cast::<ACE_HEADER>();
    let sid_offset = offset_of!(ACCESS_ALLOWED_ACE, SidStart);
    let sid_bytes = GetLengthSid(user.sid()) as usize;
    if u32::from(header.AceType) != ACCESS_ALLOWED_ACE_TYPE
      || usize::from(header.AceSize) != sid_offset + sid_bytes
    {
      return Err(Failure::Io);
    }
    let allow = &*ace.cast::<ACCESS_ALLOWED_ACE>();
    let flags = INHERITED_ACE
      | if dir {
        OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
      } else {
        0
      };
    let sid = ace.byte_add(sid_offset);
    if u32::from(header.AceFlags) & !flags != 0
      || (allow.Mask != FILE_ALL_ACCESS
        && (dir || allow.Mask != PRIVATE_FILE))
      || usize::from(*sid.cast::<u8>().add(1)) * 4 + 8
        != sid_bytes
      || IsValidSid(sid) == 0
      || EqualSid(sid, user.sid()) == 0
    {
      return Err(Failure::Io);
    }
  }
  Ok(control & SE_DACL_PROTECTED != 0)
}

/// Supply the private descriptor at creation, before any
/// name can be opened. FILE_OPEN_IF ignores it for a pre-
/// existing object, which is checked separately by handle.
pub(super) fn create<T>(
  dir: bool,
  operation: impl FnOnce(*const SECURITY_DESCRIPTOR) -> Result<T>,
) -> Result<T> {
  let user = User::process()?;
  let mut descriptor = SECURITY_DESCRIPTOR::default();
  let sd = (&mut descriptor as *mut SECURITY_DESCRIPTOR).cast();
  let mut storage = [0u32; WORDS + 4];
  let acl = storage.as_mut_ptr().cast::<ACL>();
  let rights = if dir { FILE_ALL_ACCESS } else { PRIVATE_FILE };
  let inherit = if dir {
    OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
  } else {
    0
  };
  // SAFETY: storage fits the ACL header, the ACE prefix
  // and the largest SID. The descriptor, ACL and process SID
  // stay live and stable throughout the synchronous operation.
  if unsafe {
    InitializeAcl(
      acl,
      size_of_val(&storage) as u32,
      ACL_REVISION,
    ) == 0
      || AddAccessAllowedAceEx(
        acl,
        ACL_REVISION,
        inherit,
        rights,
        user.sid(),
      ) == 0
      || InitializeSecurityDescriptor(
        sd,
        SECURITY_DESCRIPTOR_REVISION,
      ) == 0
      || SetSecurityDescriptorOwner(sd, user.sid(), 0) == 0
      || SetSecurityDescriptorDacl(sd, 1, acl, 0) == 0
      || SetSecurityDescriptorControl(
        sd,
        SE_DACL_PROTECTED,
        SE_DACL_PROTECTED,
      ) == 0
      || IsValidSecurityDescriptor(sd) == 0
  } {
    return Err(Failure::Io);
  }
  operation(&descriptor)
}

#[cfg(test)]
#[test]
fn a_different_sid_cannot_own_the_directory() {
  let root = super::tests::Fixture::new();
  let dir = root.open();
  let mut other = User([0; WORDS]);
  let mut len = SECURITY_MAX_SID_SIZE;
  // SAFETY: the buffer fits a well-known SID and is aligned.
  assert_ne!(
    unsafe {
      CreateWellKnownSid(
        WinWorldSid,
        null_mut(),
        other.0.as_mut_ptr().cast(),
        &mut len,
      )
    },
    0
  );
  assert!(check_owner(&dir.file, true, &other).is_err());
  assert!(check(&dir.file, true).unwrap());
}
