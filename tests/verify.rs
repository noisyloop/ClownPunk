//! Runs the real program: `clownpunk --verify <file>`, with no display.
use std::process::Command;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.replay");

/// Exit code and output, plus a check that the player's save isn't touched.
fn verify(name: &str, bytes: &[u8]) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("clownpunk-verify-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (file, save) = (dir.join("run.replay"), dir.join("save.txt"));
    std::fs::write(&file, bytes).unwrap();
    std::fs::write(&save, "money=7\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_clownpunk"))
        .arg("--verify")
        .arg(&file)
        .env("CLOWNPUNK_SAVE", &save)
        .env("HOME", &dir)
        .env_remove("XDG_DATA_HOME")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert_eq!(std::fs::read_to_string(&save).unwrap(), "money=7\n");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "it writes no files at all");
    std::fs::remove_dir_all(&dir).unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn the_sample_verifies_and_changed_copies_do_not() {
    let good = std::fs::read(SAMPLE).unwrap();
    let (code, text) = verify("good", &good);
    assert!(code == 0 && text.starts_with("VERIFIED\n"), "{text}");
    assert_eq!(verify("again", &good).1, text);

    let score = 8 + good[7] as usize + 8 + 13;
    let mut richer = good.clone();
    richer[score + 1] ^= 0x10;
    let (code, text) = verify("score", &richer);
    assert!(code == 1 && text.starts_with("MISMATCH\n"), "{text}");

    let mut newer = good.clone();
    newer[5] += 1;
    let (code, text) = verify("version", &newer);
    assert!(code == 2 && text.starts_with("UNSUPPORTED VERSION\n"), "{text}");

    let (code, text) = verify("cut", &good[..good.len() / 2]);
    assert!(code == 3 && text.starts_with("INVALID FILE\n"), "{text}");
}

#[test]
fn a_missing_file_name_is_explained() {
    let out = Command::new(env!("CARGO_BIN_EXE_clownpunk")).arg("--verify").output().unwrap();
    assert!(out.status.code() == Some(3) && String::from_utf8_lossy(&out.stderr).contains("Usage"));
}
