#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod app;
mod cli;
#[cfg(target_os = "linux")]
mod search;
mod terminal;
#[cfg(all(test, target_os = "linux"))]
mod tests;
#[cfg(target_os = "linux")]
mod view;
#[cfg(target_os = "linux")]
mod worker;

fn main() -> std::process::ExitCode {
  terminal::run()
}
