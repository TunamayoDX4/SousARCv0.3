use super::{
  BuildArgs, Resource,
  artifacts::{build_servers, native_options, run_artifacts},
  output::Output,
  provenance::{host_target, rustc_info},
};
use crate::build::copy_tree;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sousarc_layout::{LogsPaths, Role};
use std::{
  collections::BTreeMap,
  fs,
  path::{Path, PathBuf},
  process::Command,
};

pub(crate) fn standalone(
  workspace: &Path,
  args: &BuildArgs,
) -> Result<()> {
  let workspace = std::path::absolute(workspace)?;
  let output =
    Output::open(&workspace, &args.output(&workspace))?;
  output.check_replacements(args)?;
  let stage = output.stage()?;
  let release = !args.debug;
  let roles: Vec<_> = [
    (Resource::Authority, Role::Authority),
    (Resource::Content, Role::Content),
  ]
  .into_iter()
  .filter_map(|(resource, role)| {
    args.selected(resource).then_some(role)
  })
  .collect();
  let tests = args.selected(Resource::Tests);
  let logs = args.selected(Resource::Logs);
  ensure!(
    !logs || cfg!(target_os = "linux"),
    "ログ閲覧ツールは Linux 専用です。"
  );
  let mut publish = Vec::new();
  if !roles.is_empty() || tests || logs {
    let rustc = rustc_info(&workspace)?;
    let target = host_target(&rustc)?;
    if !roles.is_empty() {
      let paths = build_servers(
        compile_cargo(),
        &workspace,
        target,
        release,
        &roles,
      )?;
      for role in roles {
        let relative = Path::new("bin").join(role.executable());
        copy_executable(
          &paths[&role],
          &stage.path().join(&relative),
        )?;
        publish.push(relative);
      }
    }
    if logs {
      let relative = Path::new("bin").join(LogsPaths::BINARY);
      build_binary(
        compile_cargo(),
        workspace.as_path(),
        target,
        release,
        LogsPaths::BINARY,
        &stage.path().join(&relative),
      )?;
      publish.push(relative);
    }
    if tests {
      let relative = PathBuf::from("tests");
      build_tests(
        &workspace,
        target,
        release,
        &stage.path().join(&relative),
      )?;
      publish.push(relative);
    }
  }
  if args.selected(Resource::Wasm) {
    let relative = PathBuf::from("wasm");
    build_wasm(
      &workspace,
      release,
      &stage.path().join(&relative),
    )?;
    publish.push(relative);
  }
  output.publish(stage, &publish)?;
  sousarc_installer::diagnostic::Progress::Compiled.send()?;
  Ok(())
}

fn compile_cargo() -> Command {
  let mut command = crate::cargo();
  for role in Role::ALL {
    command.env_remove(role.build_info_env());
  }
  command
}

pub(crate) fn build_installer(
  workspace: &Path,
  destination: &Path,
) -> Result<()> {
  let rustc = rustc_info(workspace)?;
  build_binary(
    compile_cargo(),
    workspace,
    host_target(&rustc)?,
    true,
    "sousarc-installer",
    destination,
  )
}

pub(super) fn build_binary(
  mut command: Command,
  workspace: &Path,
  target: &str,
  release: bool,
  name: &str,
  destination: &Path,
) -> Result<()> {
  command.args(["build", "-p", name, "--bin", name]);
  native_options(&mut command, workspace, target, release)?;
  let artifacts = run_artifacts(command)?;
  let [binary] = artifacts.as_slice() else {
    anyhow::bail!(
      "Cargo の実行ファイル報告が1件ではありません。"
    );
  };
  ensure!(
    binary["target"]["kind"][0] == "bin"
      && binary["target"]["name"] == name
      && binary["profile"]["test"] != true,
    "Cargo が異なる実行ファイルを報告しました。"
  );
  let source = binary["executable"]
    .as_str()
    .context("実行ファイルがありません。")?;
  copy_executable(Path::new(source), destination)
}

fn copy_executable(
  source: &Path,
  destination: &Path,
) -> Result<()> {
  ensure!(
    source.symlink_metadata()?.is_file(),
    "Cargo executable is not a regular file: {}",
    source.display()
  );
  fs::create_dir_all(destination.parent().unwrap())?;
  ensure!(
    !destination.try_exists()?,
    "Duplicate artifact {}",
    destination.display()
  );
  fs::copy(source, destination).with_context(|| {
    format!("Copy executable {}", source.display())
  })?;
  Ok(())
}

fn workspace_packages(
  workspace: &Path,
) -> Result<BTreeMap<String, String>> {
  use sousarc_installer::diagnostic::Cause;
  let (status, bytes) = sousarc_installer::child::capture(
    compile_cargo().current_dir(workspace).args([
      "metadata",
      "--locked",
      "--no-deps",
      "--format-version=1",
    ]),
    16 * 1024 * 1024,
  )
  .context(Cause::InvalidOutput)?;
  ensure!(status.success(), Cause::BuildProcess);
  let metadata: Value = serde_json::from_slice(&bytes)
    .context(Cause::InvalidOutput)?;
  let members = metadata["workspace_members"]
    .as_array()
    .context("Missing workspace_members")?;
  let packages = metadata["packages"]
    .as_array()
    .context("Missing workspace packages")?;
  let mut names = BTreeMap::new();
  for package in packages {
    if members.contains(&package["id"]) {
      let id =
        package["id"].as_str().context("Missing package id")?;
      let name = package["name"]
        .as_str()
        .context("Missing package name")?;
      ensure!(
        !name.is_empty()
          && name.bytes().all(|b| b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_')),
        Cause::InvalidOutput
      );
      names.insert(id.to_owned(), name.to_owned());
    }
  }
  Ok(names)
}

fn build_tests(
  workspace: &Path,
  target: &str,
  release: bool,
  out: &Path,
) -> Result<()> {
  let packages = workspace_packages(workspace)?;
  fs::create_dir_all(out.join("examples"))?;
  let mut command = compile_cargo();
  command.args(["test", "--workspace", "--no-run"]);
  native_options(&mut command, workspace, target, release)?;
  for artifact in run_artifacts(command)? {
    let id = artifact["package_id"]
      .as_str()
      .context("Missing test package id")?;
    let Some(package) = packages.get(id) else {
      continue;
    };
    let kind = artifact["target"]["kind"][0]
      .as_str()
      .unwrap_or_default();
    // A library can have kinds such as cdylib and rlib. The test profile flag
    // distinguishes the harness from ordinary binaries built for integration tests.
    if artifact["profile"]["test"] != true || kind == "example"
    {
      continue;
    }
    let source =
      Path::new(artifact["executable"].as_str().unwrap());
    let name = source
      .file_name()
      .context("Missing test executable name")?;
    copy_executable(source, &out.join(package).join(name))?;
  }

  let mut command = compile_cargo();
  command.args(["build", "--workspace", "--examples"]);
  native_options(&mut command, workspace, target, release)?;
  for artifact in run_artifacts(command)? {
    if artifact["target"]["kind"][0] != "example" {
      continue;
    }
    let id = artifact["package_id"]
      .as_str()
      .context("Missing example package id")?;
    if !packages.contains_key(id) {
      continue;
    }
    let source =
      Path::new(artifact["executable"].as_str().unwrap());
    let name = source
      .file_name()
      .context("Missing example executable name")?;
    copy_executable(source, &out.join("examples").join(name))?;
  }
  Ok(())
}

fn build_wasm(
  workspace: &Path,
  release: bool,
  out: &Path,
) -> Result<()> {
  let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
  build_wasm_with(
    workspace,
    release,
    out,
    sousarc_installer::child::command("wasm-pack"),
    sousarc_installer::child::command(npm),
  )
}

fn build_wasm_with(
  workspace: &Path,
  release: bool,
  out: &Path,
  mut wasm_pack: Command,
  mut npm: Command,
) -> Result<()> {
  fs::create_dir(out)?;
  let ssdf = out.join("ssdf");
  crate::run(
    wasm_pack
      .current_dir(workspace)
      .env(
        "CARGO_TARGET_DIR",
        crate::build::target_dir(workspace)?,
      )
      .arg("build")
      .arg(workspace.join("crates/ssdf"))
      .args(["--target", "web", "--out-dir"])
      .arg(&ssdf)
      .args([
        "--no-gitignore",
        if release { "--release" } else { "--dev" },
        "--",
        "--locked",
      ]),
    "Build SSDF WASM",
  )?;
  check_wasm_package(&ssdf)?;

  // npm ci uses the checked-in lock (including its tarball integrity) in a
  // temporary project. This never rebuilds the WebUI or changes node_modules
  // in the source tree.
  let npm_project = tempfile::tempdir_in(out)?;
  for file in ["package.json", "package-lock.json"] {
    fs::copy(
      workspace.join("web").join(file),
      npm_project.path().join(file),
    )?;
  }
  crate::run(
    npm.current_dir(npm_project.path()).args([
      "ci",
      "--omit=dev",
      "--ignore-scripts",
      "--no-audit",
      "--no-fund",
    ]),
    "Install locked Lindera WASM package",
  )?;
  let source =
    npm_project.path().join("node_modules/lindera-wasm");
  check_wasm_package(&source)?;
  ensure!(
    source.join("LICENSE").is_file(),
    "Missing Lindera WASM license"
  );
  let lock: Value = serde_json::from_slice(&fs::read(
    npm_project.path().join("package-lock.json"),
  )?)?;
  let version =
    lock["packages"]["node_modules/lindera-wasm"]["version"]
      .as_str()
      .context("Missing locked Lindera version")?;
  let manifest: Value = serde_json::from_slice(&fs::read(
    source.join("package.json"),
  )?)?;
  ensure!(
    manifest["name"] == "lindera-wasm"
      && manifest["version"] == version,
    "Installed Lindera WASM does not match the lockfile"
  );
  copy_tree(&source, &out.join("lindera"))?;
  Ok(())
}

fn check_wasm_package(dir: &Path) -> Result<()> {
  let mut js = false;
  let mut ts = false;
  let mut wasm = false;
  for entry in fs::read_dir(dir)? {
    let entry = entry?;
    if entry.file_type()?.is_file() {
      let path = entry.path();
      js |= path.extension().is_some_and(|ext| ext == "js");
      ts |= path.extension().is_some_and(|ext| ext == "ts");
      wasm |= path.extension().is_some_and(|ext| ext == "wasm");
    }
  }
  ensure!(
    js && ts && wasm && dir.join("package.json").is_file(),
    "Incomplete WASM package: {}",
    dir.display()
  );
  Ok(())
}

#[cfg(all(test, unix))]
mod tests {
  use super::*;

  #[test]
  fn wasm_packages_use_the_selected_profile_and_locked_npm_distribution()
   {
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path();
    fs::create_dir(workspace.join("web")).unwrap();
    fs::write(workspace.join("web/package.json"), "{}")
      .unwrap();
    fs::write(
      workspace.join("web/package-lock.json"),
      r#"{"packages":{"node_modules/lindera-wasm":{"version":"7.3.0"}}}"#,
    ).unwrap();
    let fake_wasm = r#"
[ "$1" = build ]
shift
shift
[ "$1" = --target ] && [ "$2" = web ]
shift 2
[ "$1" = --out-dir ]
out=$2
shift 2
[ "$1" = --no-gitignore ]
profile=$2
shift 2
[ "$1" = -- ] && [ "$2" = --locked ]
mkdir "$out"
printf '%s' "$profile" > "$out/ssdf.js"
touch "$out/ssdf.d.ts" "$out/ssdf.wasm" "$out/package.json"
"#;
    let fake_npm = r#"
[ "$1" = ci ] && [ "$2" = --omit=dev ] && [ "$3" = --ignore-scripts ]
[ -f package-lock.json ] && [ -f package.json ]
out=node_modules/lindera-wasm
mkdir -p "$out"
printf '{"name":"lindera-wasm","version":"7.3.0"}' > "$out/package.json"
touch "$out/lindera_wasm.js" "$out/lindera_wasm.d.ts" "$out/lindera_wasm_bg.wasm" "$out/opfs.js" "$out/opfs.d.ts" "$out/LICENSE"
"#;
    for (release, expected) in
      [(false, "--dev"), (true, "--release")]
    {
      let out = workspace.join(expected);
      let mut wasm =
        sousarc_installer::child::command("/bin/sh");
      wasm.args(["-ec", fake_wasm, "wasm-pack"]);
      let mut npm =
        sousarc_installer::child::command("/bin/sh");
      npm.args(["-ec", fake_npm, "npm"]);
      build_wasm_with(workspace, release, &out, wasm, npm)
        .unwrap();
      assert!(
        fs::read_to_string(out.join("ssdf/ssdf.js")).unwrap()
          == expected
      );
      assert!(out.join("lindera/LICENSE").is_file());
      assert!(out.join("lindera/opfs.js").is_file());
      assert!(
        out.join("lindera/lindera_wasm_bg.wasm").is_file()
      );
      assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    }
    assert!(!workspace.join("web/node_modules").exists());
  }
}
