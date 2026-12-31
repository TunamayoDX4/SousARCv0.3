//! WebAuthn RP policy shared by SousARC and the isolated
//! preflight. Only the redacted observation is built for WASM.

#[cfg(not(target_arch = "wasm32"))]
mod rp;
#[cfg(not(target_arch = "wasm32"))]
pub use rp::{
  Rejection, allowed, finish_authentication,
  finish_registration, start_authentication,
  start_registration, update,
};

#[cfg(any(target_arch = "wasm32", test))]
mod observation;

#[cfg(any(target_arch = "wasm32", test))]
pub use observation::{Observation, inspect_header};
