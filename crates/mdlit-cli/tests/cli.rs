use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mdlit"))
}

fn root_file(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn fixture_document(name: &str) -> PathBuf {
    root_file(&format!("tests/fixtures/documents/{name}"))
}

fn fixture_expected(name: &str) -> PathBuf {
    root_file(&format!("tests/fixtures/expected/{name}"))
}

#[test]
fn check_succeeds_without_stdout_or_diagnostics() {
    let output = binary()
        .args(["check", root_file("examples/basic.md").to_str().unwrap()])
        .output()
        .expect("run mdlit");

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
        .expect("run mdlit");

    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("basic.py")).expect("read fixture")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn phase2_fixtures_have_stable_golden_output() {
    for (document, expected) in [
        ("ordering-late-dependency", "ordering-late-dependency.py"),
        ("root", "root.py"),
        ("once-nested", "once-nested.py"),
        ("once-extension", "once-extension.py"),
        ("once-extension-nested", "once-extension-nested.py"),
        ("crlf", "crlf.py"),
    ] {
        let output = binary()
            .args([
                "emit",
                fixture_document(&format!("{document}.md"))
                    .to_str()
                    .unwrap(),
                "--language",
                "python",
            ])
            .output()
            .expect("run mdlit");

        assert!(output.status.success(), "{document}: {output:?}");
        if document == "root" {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                stderr,
                format!(
                    "{}:1:1: warning[MDLIT010]: block `$unused` is unreachable from the explicit `python` root and will be skipped\n",
                    fixture_document("root.md").display()
                )
            );
        } else {
            assert!(output.stderr.is_empty(), "{document}: warnings");
        }
        assert_eq!(
            output.stdout,
            std::fs::read(fixture_expected(expected)).expect("read fixture"),
            "{document}"
        );
    }
}

#[test]
fn markdown_variants_and_language_selection_are_supported() {
    let variants = binary()
        .args([
            "emit",
            fixture_document("markdown-variants.md").to_str().unwrap(),
            "--language",
            "py3",
        ])
        .output()
        .expect("run mdlit");
    assert!(variants.status.success());
    assert_eq!(variants.stdout, "value = \"π\"\n".as_bytes());

    let mixed = binary()
        .args([
            "check",
            fixture_document("mixed-languages.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");
    assert!(mixed.status.success());
    assert!(mixed.stdout.is_empty());
    assert!(mixed.stderr.is_empty());

    let mixed_roots = binary()
        .args([
            "emit",
            fixture_document("mixed-roots.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run mdlit");
    assert!(mixed_roots.status.success());
    assert_eq!(mixed_roots.stdout, b"print('python')\n");
}

#[test]
fn invalid_phase2_documents_never_write_partial_source() {
    for document in [
        "duplicate-root",
        "root-extension",
        "once-duplicate",
        "once-root-outside",
        "extension-missing-base",
        "extension-duplicate-base",
        "extension-role-conflict",
        "once-cycle",
    ] {
        let output = binary()
            .args([
                "emit",
                fixture_document(&format!("{document}.md"))
                    .to_str()
                    .unwrap(),
                "--language",
                "python",
            ])
            .output()
            .expect("run mdlit");

        if document == "once-root-outside" {
            assert!(output.status.success(), "{document}: {output:?}");
            assert_eq!(output.stdout, b"print('root')\n");
        } else {
            assert!(!output.status.success(), "{document}: {output:?}");
            assert!(output.stdout.is_empty(), "{document}");
        }
    }
}

#[test]
fn unused_once_warnings_are_deterministic() {
    let output = binary()
        .args([
            "emit",
            fixture_document("once-unused.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("once-unused.py")).expect("read fixture")
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "{}:1:1: warning[MDLIT010]: include-once block `$unused` is unused and will be skipped\n",
            fixture_document("once-unused.md").display()
        )
    );
}

#[test]
fn warnings_can_be_denied_without_writing_source() {
    let output = binary()
        .args([
            "emit",
            fixture_document("root.md").to_str().unwrap(),
            "--language",
            "python",
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("warning denied"));

    let check = binary()
        .args([
            "check",
            fixture_document("root.md").to_str().unwrap(),
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");
    assert!(!check.status.success());
    assert!(check.stdout.is_empty());
    assert!(String::from_utf8_lossy(&check.stderr).contains("warning denied"));
}

#[test]
fn check_rejects_each_phase1_invalid_fixture() {
    for (document, code) in [
        ("missing-reference", "MDLIT007"),
        ("duplicate-id", "MDLIT003"),
        ("cycle", "MDLIT009"),
    ] {
        let output = binary()
            .args([
                "check",
                fixture_document(&format!("{document}.md"))
                    .to_str()
                    .unwrap(),
            ])
            .output()
            .expect("run mdlit");
        assert!(!output.status.success(), "{document}");
        assert!(output.stdout.is_empty(), "{document}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code), "{document}: {stderr}");
        assert!(
            stderr.contains(&format!("{document}.md:")),
            "{document}: {stderr}"
        );
    }
}

#[test]
fn invalid_documents_never_write_partial_source() {
    let output = binary()
        .args([
            "emit",
            fixture_document("missing-reference.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run mdlit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostics");
    assert!(stderr.contains("missing-reference.md:2:1"));
    assert!(stderr.contains("MDLIT007"));
}

#[test]
fn command_can_use_temporary_markdown_files() {
    let path = std::env::temp_dir().join(format!("mdlit-cli-{}.md", std::process::id()));
    std::fs::write(&path, "```python $main\nprint('ok')\n```\n").expect("write temporary fixture");
    let output = binary()
        .args(["check", path.to_str().unwrap()])
        .output()
        .expect("run mdlit");
    let _ = std::fs::remove_file(&path);
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn emitted_source_can_be_piped_to_python() {
    let output = binary()
        .args([
            "emit",
            root_file("examples/basic.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run mdlit");
    assert!(output.status.success());

    let mut python = Command::new("python3")
        .args(["-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run python3");
    python
        .stdin
        .take()
        .expect("python stdin")
        .write_all(&output.stdout)
        .expect("pipe generated source");
    let result = python.wait_with_output().expect("wait for python3");
    assert!(result.status.success());
    assert_eq!(result.stdout, b"5\n");
}

#[test]
fn pytest_example_matches_golden_source() {
    let output = binary()
        .args([
            "emit",
            root_file("examples/pytest.md").to_str().unwrap(),
            "--language",
            "python",
        ])
        .output()
        .expect("run mdlit");
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("pytest.py")).expect("read fixture")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn run_executes_generated_source_and_forwards_status() {
    let output = binary()
        .args([
            "run",
            root_file("examples/basic.md").to_str().unwrap(),
            "--interpreter",
            "python3",
            "--cwd",
            root_file(".").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"5\n");
    assert!(output.stderr.is_empty());

    let failure = binary()
        .args([
            "run",
            fixture_document("run-failure.md").to_str().unwrap(),
            "--interpreter",
            "python3",
        ])
        .output()
        .expect("run mdlit");
    assert_eq!(failure.status.code(), Some(7));
    assert!(failure.stdout.is_empty());

    let missing_interpreter = binary()
        .args([
            "run",
            root_file("examples/basic.md").to_str().unwrap(),
            "--interpreter",
            "mdlit-interpreter-does-not-exist",
        ])
        .output()
        .expect("run mdlit");
    assert!(!missing_interpreter.status.success());
    assert!(missing_interpreter.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing_interpreter.stderr).contains("MDLIT015"));
}

#[test]
fn check_reports_unreadable_files_and_invalid_arguments() {
    let unreadable = binary()
        .args([
            "check",
            fixture_document("no-such-file.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");
    assert!(!unreadable.status.success());
    assert!(unreadable.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unreadable.stderr).contains("MDLIT014"));

    let invalid = binary().args(["check"]).output().expect("run mdlit");
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("MDLIT013"));
}

#[test]
fn language_is_required_and_non_python_is_rejected() {
    let missing = binary()
        .args(["emit", root_file("examples/basic.md").to_str().unwrap()])
        .output()
        .expect("run mdlit");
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
        .expect("run mdlit");
    assert!(!unsupported.status.success());
    assert!(unsupported.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("MDLIT012"));
}
