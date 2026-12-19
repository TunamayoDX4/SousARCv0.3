use super::*;
use sousarc_layout::BuildInfo;
use std::cell::Cell;

fn run(command: &mut Command) -> String {
  let output = command.output().unwrap();
  assert!(
    output.status.success(),
    "{:?}: {}",
    command,
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8(output.stdout).unwrap().trim().into()
}

fn git(root: &Path, args: &[&str]) -> String {
  run(Command::new("git").current_dir(root).args(args))
}

// Compile only two dependency-free binaries, each printing its compile-time
// JSON. This exercises Cargo's actual artifact and environment handling.
fn fixture() -> TempDir {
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
        "fn main() {{ print!(\"{{}}\", option_env!({:?}).unwrap()); }}\n",
        role.build_info_env()
      ),
    ).unwrap();
  }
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

fn fake_web(_: &Path) -> Result<TempDir> {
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
  let output =
    Command::new(layout.executable()).output().unwrap();
  assert!(output.status.success());
  assert_eq!(output.stdout, json);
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
    Path::new("/"),
    &plan,
    cargo,
    fake_web,
  )
  .unwrap();
  // One version query and one build of both packages.
  assert_eq!(cargo_calls.get(), 2);
  assert!(!workspace.path().join("wrong-target").exists());
  assert!(
    workspace
      .path()
      .join(crate::build::ISOLATED_TARGET)
      .is_dir()
  );
  let authority = staged_server(stage.path(), Role::Authority);
  let content = staged_server(stage.path(), Role::Content);
  assert_eq!(
    authority.git.commit,
    git(workspace.path(), &["rev-parse", "HEAD"])
  );
  assert_eq!(
    authority.git.branch.as_deref(),
    Some("compile-test")
  );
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
    workspace.path(),
    &plan,
    cargo,
    |_| panic!("unexpected Web build"),
  )
  .unwrap();
  // A version query plus a build for each distinct profile.
  assert_eq!(cargo_calls.get(), 3);
  let authority = staged_server(stage.path(), Role::Authority);
  let content = staged_server(stage.path(), Role::Content);
  assert!(authority.git.dirty);
  assert_eq!(authority.git.branch, None);
  assert!(authority.build.release);
  assert!(!content.build.release);
  assert_eq!(authority.build.target, "servers");
  assert_eq!(
    authority.build.destination,
    workspace.path().to_str().unwrap()
  );
  let layout = Layout::new(stage.path(), Role::Content);
  assert!(!layout.frontend().exists());
  assert!(!layout.web_info().exists());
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
    workspace.path(),
    &plan,
    crate::cargo,
    |_| panic!("unexpected Web build"),
  )
  .unwrap();
  let authority = staged_server(stage.path(), Role::Authority);
  assert_eq!(authority.build.target, "authority");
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
    workspace.path(),
    &plan,
    || {
      cargo_calls.set(cargo_calls.get() + 1);
      crate::cargo()
    },
    fake_web,
  )
  .unwrap();
  assert_eq!(cargo_calls.get(), 1);
  for role in Role::ALL {
    let layout = Layout::new(stage.path(), role);
    assert!(!layout.executable().exists());
    assert!(!layout.build_info().exists());
  }
  let layout = Layout::new(stage.path(), Role::Content);
  let web =
    BuildInfo::read(&layout.web_info(), Role::Content).unwrap();
  assert_eq!(web.build.target, "web");
  assert!(!web.build.release);
  assert!(layout.frontend().join("assets/app.wasm").is_file());
}
