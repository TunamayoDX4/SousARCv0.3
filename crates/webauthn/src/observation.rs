use sha2::{Digest, Sha256};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// A hint for the operator, never an authentication result.
/// Do not export the RP hash, full counter, AAGUID or key ID.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Observation {
  pub rp_matches: bool,
  pub up: bool,
  pub uv: bool,
  pub be: bool,
  pub bs: bool,
  pub attested_data: bool,
  pub extensions: bool,
  pub counter_nonzero: bool,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn inspect_header(
  data: &[u8],
  rp_id: &str,
) -> Option<Observation> {
  let header = data.get(..37)?;
  let flags = header[32];
  Some(Observation {
    rp_matches: header[..32] == Sha256::digest(rp_id)[..],
    up: flags & 1 != 0,
    uv: flags & 4 != 0,
    be: flags & 8 != 0,
    bs: flags & 16 != 0,
    attested_data: flags & 64 != 0,
    extensions: flags & 128 != 0,
    counter_nonzero: header[33..] != [0; 4],
  })
}

#[test]
fn observes_only_the_fixed_header() {
  let mut data = [0; 65];
  data[..32].copy_from_slice(&Sha256::digest("localhost"));
  data[32] = 0x45;
  data[37..].fill(255);
  assert!(inspect_header(&data[..36], "localhost").is_none());
  let reg = inspect_header(&data, "localhost").unwrap();
  assert!(
    reg.rp_matches && reg.up && reg.uv && reg.attested_data
  );
  assert!(
    !reg.be
      && !reg.bs
      && !reg.counter_nonzero
      && !reg.extensions
  );
  data[32] = 0x99;
  data[36] = 1;
  let get = inspect_header(&data, "other.test").unwrap();
  assert!(!get.rp_matches && get.up && !get.uv);
  assert!(
    get.be && get.bs && get.counter_nonzero && get.extensions
  );
}
