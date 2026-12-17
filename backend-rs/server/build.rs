// Mirrors backend/build.gradle.kts gitProperties. Never query a remote or read user identity.
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() { return None; }
    let line = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (!line.is_empty() && !line.contains(['\r', '\n'])).then_some(line)
}

fn watch(path: &str) {
    if let Some(file) = git(&["rev-parse", "--git-path", path])
        && std::path::Path::new(&file).exists()
    {
        println!("cargo:rerun-if-changed={file}");
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    watch("HEAD");
    watch("packed-refs");
    // A packed branch gets its first loose ref on the next commit.
    watch("refs/heads");
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&reference);
    }
    let Some(commit) = git(&["show", "-s", "--format=%H %ct", "HEAD"]) else { return };
    let Some((id, time)) = commit.split_once(' ') else { return };
    let branch = git(&["branch", "--show-current"]).unwrap_or_else(|| id.to_owned());
    println!("cargo:rustc-env=YH_GIT_ID={id}");
    println!("cargo:rustc-env=YH_GIT_TIME={time}");
    println!("cargo:rustc-env=YH_GIT_BRANCH={branch}");
}
