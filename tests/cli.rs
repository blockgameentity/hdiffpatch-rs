//! End-to-end tests for the `hdiffpatch` command-line binary.

use hdiffpatch_rs as hdp;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tmp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("hdp_cli_{}_{}", std::process::id(), name));
    if p.exists() {
        fs::remove_dir_all(&p).ok();
    }
    fs::create_dir_all(&p).unwrap();
    p
}

fn cli(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hdiffpatch"))
        .args(args)
        .output()
        .expect("run hdiffpatch")
}

fn sample(len: usize, salt: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i % 251) as u8 ^ if i % 97 == 0 { salt } else { 0 })
        .collect()
}

#[test]
fn cli_diff_patch_info_roundtrip() {
    let dir = tmp_dir("single");
    let old = sample(64 * 1024, 0);
    let new = sample(80 * 1024, 0x5a);
    let (old_p, new_p) = (dir.join("old.bin"), dir.join("new.bin"));
    fs::write(&old_p, &old).unwrap();
    fs::write(&new_p, &new).unwrap();

    // Output parents do not exist yet: the CLI must create them.
    let diff_p = dir.join("diffs/nested/d.hdiffz");
    let out_p = dir.join("out/nested/new.bin");

    let o = cli(&[
        Path::new("-l"),
        Path::new("19"),
        Path::new("diff"),
        &old_p,
        &new_p,
        &diff_p,
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // The --level flag reaches the library.
    let want = hdp::diff(&old, &new, hdp::DiffOptions::default().level(19)).unwrap();
    assert_eq!(fs::read(&diff_p).unwrap(), want);

    let o = cli(&[Path::new("patch"), &old_p, &diff_p, &out_p]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read(&out_p).unwrap(), new);

    let o = cli(&[Path::new("info"), &diff_p]);
    assert!(o.status.success());
    let stdout = String::from_utf8(o.stdout).unwrap();
    assert!(
        stdout.contains(&format!("old:   {} bytes", old.len())),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("new:   {} bytes", new.len())),
        "{stdout}"
    );
}

#[test]
fn cli_failure_sets_exit_code() {
    let dir = tmp_dir("fail");
    let old_p = dir.join("old.bin");
    let diff_p = dir.join("bogus.hdiffz");
    fs::write(&old_p, b"old").unwrap();
    fs::write(&diff_p, b"definitely not a diff").unwrap();

    let o = cli(&[Path::new("patch"), &old_p, &diff_p, &dir.join("out.bin")]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("error: patch failed"));
    assert!(!dir.join("out.bin").exists());
}

#[test]
fn cli_dir_roundtrip() {
    let root = tmp_dir("dir");
    let (old_d, new_d) = (root.join("old"), root.join("new"));
    fs::create_dir_all(old_d.join("sub")).unwrap();
    fs::create_dir_all(new_d.join("sub")).unwrap();
    fs::write(old_d.join("a.txt"), b"hello a").unwrap();
    fs::write(new_d.join("a.txt"), b"hello a edited").unwrap();
    fs::write(new_d.join("sub/c.txt"), b"brand new file c").unwrap();
    let diff_p = root.join("diffs/dir.hdiffz");
    let out_d = root.join("out");

    let o = cli(&[Path::new("diff-dir"), &old_d, &new_d, &diff_p]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let o = cli(&[Path::new("patch-dir"), &old_d, &diff_p, &out_d]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));

    assert_eq!(fs::read(out_d.join("a.txt")).unwrap(), b"hello a edited");
    assert_eq!(
        fs::read(out_d.join("sub/c.txt")).unwrap(),
        b"brand new file c"
    );
}

#[test]
fn cli_patch_dir_refuses_old_dir_as_output() {
    let root = tmp_dir("same");
    let (old_d, new_d) = (root.join("old"), root.join("new"));
    fs::create_dir_all(&old_d).unwrap();
    fs::create_dir_all(&new_d).unwrap();
    fs::write(old_d.join("a.txt"), b"old").unwrap();
    fs::write(new_d.join("a.txt"), b"new").unwrap();
    let diff_p = root.join("dir.hdiffz");
    assert!(cli(&[Path::new("diff-dir"), &old_d, &new_d, &diff_p])
        .status
        .success());

    let o = cli(&[Path::new("patch-dir"), &old_d, &diff_p, &old_d]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("must not equal old_dir"));
    assert_eq!(fs::read(old_d.join("a.txt")).unwrap(), b"old");
}
