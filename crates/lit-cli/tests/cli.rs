use std::path::PathBuf;
use std::process::Command;

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lit"))
}

fn root_file(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

#[test]
fn check_succeeds_without_stdout_or_diagnostics() {
    let output = binary()
        .args(["check", root_file("examples/basic.md").to_str().unwrap()])
        .output()
        .expect("run lit");

    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn emit_matches_golden_source() {
    let output = binary()
        .args([
            "emit",
            root_file("examples/basic.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run lit");

    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        std::fs::read(root_file("tests/fixtures/basic.py")).expect("read fixture")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn invalid_documents_never_write_partial_source() {
    let output = binary()
        .args([
            "emit",
            root_file("tests/fixtures/missing-reference.md")
                .to_str()
                .unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run lit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostics");
    assert!(stderr.contains("missing-reference.md:2:1"));
    assert!(stderr.contains("LIT007"));
}

#[test]
fn language_is_required_and_non_python_is_rejected() {
    let missing = binary()
        .args(["emit", root_file("examples/basic.md").to_str().unwrap()])
        .output()
        .expect("run lit");
    assert!(!missing.status.success());
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("requires --language"));

    let unsupported = binary()
        .args([
            "emit",
            root_file("examples/basic.md").to_str().unwrap(),
            "--language",
            "rust",
        ])
        .output()
        .expect("run lit");
    assert!(!unsupported.status.success());
    assert!(unsupported.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("LIT012"));
}
