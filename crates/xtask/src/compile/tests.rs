use super::*;
use sousarc_layout::BuildInfo;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::cell::Cell;

fn run(command: &mut Command) -> String {
  let output = command.output().unwrap();
  assert!(output.status.success());
  String::from_utf8(output.stdout).unwrap().trim().into()
}

fn git(root: &Path, args: &[&str]) -> String {
  run(Command::new("git").current_dir(root).args(args))
}

// Compile dependency-free fixtures, with the servers printing their compile-time
// JSON. This exercises Cargo's actual artifact and environment handling.
pub(crate) fn fixture() -> TempDir {
  let workspace = tempfile::tempdir().unwrap();
  let root = workspace.path();
  fs::write(
    root.join("Cargo.toml"),
    "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n",
  )
  .unwrap();
  fs::write(root.join(".gitignore"), "/target/\n").unwrap();
  for role in Role::ALL {
    let package = root.join("crates").join(role.name());
    fs::create_dir_all(package.join("src")).unwrap();
    fs::write(
      package.join("Cargo.toml"),
      format!(
        "[package]\nname = {:?}\nversion = \"0.0.0\"\nedition = \"2024\"\n[[bin]]\nname = {:?}\npath = \"src/main.rs\"\n",
        role.package(), role.binary()
      ),
    ).unwrap();
    fs::write(
      package.join("src/main.rs"),
      format!(
        "fn main() {{ print!(\"{{}}\", option_env!({:?}).unwrap_or(\"no deployment info\")); }}\n",
        role.build_info_env()
      ),
    ).unwrap();
  }
  let viewer = root.join("crates/logs");
  fs::create_dir_all(viewer.join("src")).unwrap();
  fs::write(
    viewer.join("Cargo.toml"),
    "[package]\nname = \"sousarc-logs\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
  ).unwrap();
  fs::write(
    viewer.join("src/main.rs"),
    r#"fn main() {
      assert!(option_env!("SOUSARC_BUILD_INFO_AUTHORITY").is_none());
      assert!(option_env!("SOUSARC_BUILD_INFO_CONTENT").is_none());
      print!("{}", if cfg!(debug_assertions) { "debug" } else { "release" });
    }"#,
  ).unwrap();
  run(
    crate::cargo()
      .current_dir(root)
      .arg("generate-lockfile"),
  );
  git(
    root,
    &["init", "--quiet", "--initial-branch=compile-test"],
  );
  git(root, &["add", "."]);
  git(
    root,
    &[
      "-c",
      "user.name=Compile Test",
      "-c",
      "user.email=test@example.invalid",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "Fixture",
    ],
  );
  workspace
}

fn fake_web(_: &Path, _: bool) -> Result<TempDir> {
  let web = tempfile::tempdir()?;
  let dist = web.path().join("dist");
  fs::create_dir_all(dist.join("assets"))?;
  fs::write(dist.join("index.html"), "index")?;
  fs::write(dist.join("assets/app.js"), "js")?;
  fs::write(dist.join("assets/app.wasm"), "wasm")?;
  Ok(web)
}

fn staged_server(root: &Path, role: Role) -> BuildInfo {
  let layout = Layout::new(root, role);
  let json = fs::read(layout.build_info()).unwrap();
  // A concurrent fork can briefly inherit the writable descriptor
  // from staging. Only retry ETXTBSY, before the server has started.
  let mut command = Command::new(layout.executable());
  let mut output = command.output();
  for ms in [2, 4, 8, 16, 32, 64] {
    if !matches!(&output, Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy)
    {
      break;
    }
    std::thread::sleep(std::time::Duration::from_millis(ms));
    output = command.output();
  }
  let output = output.unwrap();
  assert!(output.status.success());
  assert!(output.stdout == json);
  BuildInfo::check_public(&output.stdout, role).unwrap();
  BuildInfo::decode(&json, role).unwrap()
}

#[test]
fn stage_grouped_and_mixed_profiles() {
  let workspace = fixture();
  let stage = tempfile::tempdir().unwrap();
  let cargo_calls = Cell::new(0);
  let cargo = || {
    cargo_calls.set(cargo_calls.get() + 1);
    let mut command = crate::cargo();
    command.env(
      "CARGO_TARGET_DIR",
      workspace.path().join("wrong-target"),
    );
    command.env("CARGO_BUILD_TARGET", "wrong-target");
    command
  };
  let plan = Plan {
    command: "prepare",
    target: "all",
    mode: Mode::System,
    roles: &[(Role::Authority, false), (Role::Content, false)],
    web: Some(true),
  };
  stage_with(
    workspace.path(),
    stage.path(),
    &plan,
    cargo,
    |workspace, release| {
      assert!(release);
      fake_web(workspace, release)
    },
  )
  .unwrap();
  // One version query and one build of both packages.
  assert_eq!(
    cargo_calls.get(),
    2 + usize::from(cfg!(target_os = "linux"))
  );
  assert!(!workspace.path().join("wrong-target").exists());
  assert!(
    crate::build::target_dir(workspace.path())
      .unwrap()
      .is_dir()
  );
  let authority = staged_server(stage.path(), Role::Authority);
  let content = staged_server(stage.path(), Role::Content);
  assert_eq!(
    authority.git.commit,
    git(workspace.path(), &["rev-parse", "HEAD"])
  );
  assert!(authority.git.branch.is_none());
  assert!(!authority.git.dirty);
  assert_eq!(authority.git, content.git);
  assert_eq!(authority.environment, content.environment);
  assert_eq!(authority.environment.os, std::env::consts::OS);
  assert_eq!(
    authority.environment.arch,
    std::env::consts::ARCH
  );
  assert!(authority.environment.rustc.starts_with("rustc "));
  assert!(authority.environment.cargo.starts_with("cargo "));
  assert!(!authority.environment.target.is_empty());
  assert!(authority.built_at.ends_with('Z'));
  assert_eq!(authority.build, content.build);
  assert_eq!(authority.build.command, "prepare");
  assert_eq!(authority.build.target, "all");
  assert_eq!(authority.build.destination, "/");
  assert_eq!(authority.build.mode, Mode::System);
  assert!(!authority.build.release);
  let layout = Layout::new(stage.path(), Role::Content);
  let web =
    BuildInfo::read(&layout.web_info(), Role::Content).unwrap();
  assert_eq!(web.build.target, "web");
  assert_eq!(web.build.destination, "/");
  assert!(web.build.release);
  assert_eq!(web.built_at, authority.built_at);
  assert_eq!(
    fs::read_to_string(layout.frontend().join("index.html"))
      .unwrap(),
    "index"
  );

  // Dirty, detached worktree and mixed build profiles.
  git(workspace.path(), &["checkout", "--quiet", "--detach"]);
  fs::write(workspace.path().join("untracked"), "dirty")
    .unwrap();
  let stage = tempfile::tempdir().unwrap();
  let plan = Plan {
    command: "build",
    target: "servers",
    mode: Mode::Development,
    roles: &[(Role::Authority, true), (Role::Content, false)],
    web: None,
  };
  cargo_calls.set(0);
  stage_with(
    workspace.path(),
    stage.path(),
    &plan,
    cargo,
    |_, _| panic!("unexpected Web build"),
  )
  .unwrap();
  // A version query plus a build for each distinct profile.
  assert_eq!(
    cargo_calls.get(),
    3 + usize::from(cfg!(target_os = "linux"))
  );
  let authority = staged_server(stage.path(), Role::Authority);
  let content = staged_server(stage.path(), Role::Content);
  assert!(authority.git.dirty);
  assert_eq!(authority.git.branch, None);
  assert!(authority.build.release);
  assert!(!content.build.release);
  assert_eq!(authority.build.target, "servers");
  assert_eq!(authority.build.destination, ".");
  assert_eq!(content.build.destination, ".");
  let layout = Layout::new(stage.path(), Role::Content);
  assert!(!layout.frontend().exists());
  assert!(!layout.web_info().exists());
  if cfg!(target_os = "linux") {
    let binary = stage.path().join(LogsPaths::EXECUTABLE);
    assert_eq!(run(&mut Command::new(binary)), "release");
    sousarc_layout::LogsBuildInfo::read(stage.path()).unwrap();
  }
}

#[test]
fn stage_authority_only_and_web_only() {
  let workspace = fixture();
  // Content must not be compiled in either operation.
  fs::write(
    workspace.path().join("crates/content/src/main.rs"),
    "compile_error!(\"unexpected Content build\");",
  )
  .unwrap();
  let stage = tempfile::tempdir().unwrap();
  let plan = Plan {
    command: "build",
    target: "authority",
    mode: Mode::Deployment,
    roles: &[(Role::Authority, false)],
    web: None,
  };
  stage_with(
    workspace.path(),
    stage.path(),
    &plan,
    crate::cargo,
    |_, _| panic!("unexpected Web build"),
  )
  .unwrap();
  let authority = staged_server(stage.path(), Role::Authority);
  assert_eq!(authority.build.target, "authority");
  assert_eq!(authority.build.destination, ".");
  let layout = Layout::new(stage.path(), Role::Content);
  assert!(!layout.executable().exists());
  assert!(!layout.build_info().exists());
  assert!(!layout.frontend().exists());
  assert!(!layout.web_info().exists());

  let stage = tempfile::tempdir().unwrap();
  let plan = Plan {
    target: "web",
    roles: &[],
    web: Some(false),
    ..plan
  };
  let cargo_calls = Cell::new(0);
  stage_with(
    workspace.path(),
    stage.path(),
    &plan,
    || {
      cargo_calls.set(cargo_calls.get() + 1);
      crate::cargo()
    },
    |workspace, release| {
      assert!(!release);
      fake_web(workspace, release)
    },
  )
  .unwrap();
  assert_eq!(cargo_calls.get(), 1);
  assert!(!stage.path().join(LogsPaths::EXECUTABLE).exists());
  assert!(!stage.path().join(LogsPaths::BUILD_INFO).exists());
  for role in Role::ALL {
    let layout = Layout::new(stage.path(), role);
    assert!(!layout.executable().exists());
    assert!(!layout.build_info().exists());
  }
  let layout = Layout::new(stage.path(), Role::Content);
  let web =
    BuildInfo::read(&layout.web_info(), Role::Content).unwrap();
  assert_eq!(web.build.target, "web");
  assert_eq!(web.build.destination, ".");
  assert!(!web.build.release);
  assert!(layout.frontend().join("assets/app.wasm").is_file());
}

#[test]
fn standalone_native_and_tests_never_execute_harnesses() {
  let _choice = sousarc_installer::conflict::select(
    sousarc_installer::conflict::Choice::Overwrite,
  );
  let workspace = fixture();
  let root = workspace.path();
  let package = root.join("crates/authority");
  let manifest = package.join("Cargo.toml");
  let mut text = fs::read_to_string(&manifest).unwrap();
  text
    .push_str("\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n");
  fs::write(manifest, text).unwrap();
  fs::write(
    package.join("src/lib.rs"),
    "#[test] fn do_not_run() { panic!(\"unit test ran\"); }",
  )
  .unwrap();
  fs::create_dir_all(package.join("tests")).unwrap();
  fs::write(
    package.join("tests/never_run.rs"),
    "#[test] fn do_not_run() { panic!(\"integration test ran\"); }",
  ).unwrap();
  fs::create_dir_all(package.join("examples")).unwrap();
  fs::write(
    package.join("examples/helper.rs"),
    "fn main() { panic!(\"example ran\"); }",
  )
  .unwrap();

  let out = root.join("compiled");
  let args = BuildArgs {
    resources: vec![Resource::Authority, Resource::Tests],
    out: Some(out.clone()),
    debug: true,
    ..Default::default()
  };
  standalone(root, &args).unwrap();
  let binary =
    out.join("bin").join(Role::Authority.executable());
  assert_eq!(
    run(&mut Command::new(&binary)),
    "no deployment info"
  );
  assert!(
    !out
      .join("bin")
      .join(Role::Content.executable())
      .exists()
  );
  assert!(!out.join("wasm").exists());
  assert!(!out.join("usr").exists());
  assert!(!out.join("etc").exists());
  let tests = out.join("tests/sousarc-authority");
  let names: Vec<_> = fs::read_dir(&tests)
    .unwrap()
    .map(|entry| {
      entry.unwrap().file_name().into_string().unwrap()
    })
    .collect();
  assert!(
    names.iter().any(|name| name.starts_with("never_run-"))
  );
  assert!(
    names
      .iter()
      .any(|name| name.starts_with("sousarc_authority-"))
  );
  assert!(names.iter().any(|name| name.starts_with("sousarc_authority_server-")));
  assert!(
    !names
      .iter()
      .any(|name| name == &Role::Authority.executable())
  );
  assert!(
    out
      .join("tests/examples")
      .join(format!("helper{}", std::env::consts::EXE_SUFFIX))
      .is_file()
  );

  // Repeating one resource keeps the other outputs. Release is the default.
  standalone(
    root,
    &BuildArgs {
      resources: vec![Resource::Authority],
      out: Some(out.clone()),
      ..Default::default()
    },
  )
  .unwrap();
  assert_eq!(
    run(&mut Command::new(binary)),
    "no deployment info"
  );
  assert!(tests.is_dir());
  fs::write(tests.join("stale"), "previous build").unwrap();
  standalone(
    root,
    &BuildArgs {
      resources: vec![Resource::Tests],
      ..args
    },
  )
  .unwrap();
  assert!(!tests.join("stale").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn standalone_logs_uses_only_the_requested_profile_and_output()
{
  let _choice = sousarc_installer::conflict::select(
    sousarc_installer::conflict::Choice::Overwrite,
  );
  let workspace = fixture();
  let root = workspace.path();
  let out = root.join("compiled");
  let server =
    out.join("bin").join(Role::Authority.executable());
  standalone(
    root,
    &BuildArgs {
      resources: vec![Resource::Authority],
      out: Some(out.clone()),
      ..Default::default()
    },
  )
  .unwrap();
  let old = fs::read(&server).unwrap();
  let viewer = out.join("bin/sousarc-logs");
  assert!(!viewer.exists());
  for (debug, profile) in [(true, "debug"), (false, "release")]
  {
    standalone(
      root,
      &BuildArgs {
        resources: vec![Resource::Logs],
        out: Some(out.clone()),
        debug,
        ..Default::default()
      },
    )
    .unwrap();
    assert_eq!(run(&mut Command::new(&viewer)), profile);
    assert!(fs::read(&server).unwrap() == old);
    assert!(!out.join("usr").exists());
    assert!(!out.join("wasm").exists());
  }
}

#[test]
fn standalone_rejects_unsafe_outputs_before_compiling() {
  let workspace = fixture();
  let root = workspace.path();
  let occupied = root.join("occupied");
  fs::create_dir(&occupied).unwrap();
  fs::write(occupied.join("existing"), "keep").unwrap();
  let options = |out| BuildArgs {
    resources: vec![Resource::Authority],
    out: Some(out),
    ..Default::default()
  };
  for path in [
    root.to_owned(),
    root.join("crates/authority/new"),
    root.join("web/new"),
    root.join(crate::build::ISOLATED_TARGET),
    occupied.clone(),
  ] {
    assert!(standalone(root, &options(path)).is_err());
  }
  assert_eq!(
    fs::read_to_string(occupied.join("existing")).unwrap(),
    "keep"
  );

  #[cfg(unix)]
  {
    let out = root.join("compiled");
    let output = output::Output::open(root, &out).unwrap();
    drop(output);
    std::os::unix::fs::symlink(&occupied, out.join("bin"))
      .unwrap();
    assert!(standalone(root, &options(out)).is_err());
    let link = root.join("linked-output");
    std::os::unix::fs::symlink(&occupied, &link).unwrap();
    assert!(standalone(root, &options(link)).is_err());
    assert_eq!(
      fs::read_to_string(occupied.join("existing")).unwrap(),
      "keep"
    );
  }
}
