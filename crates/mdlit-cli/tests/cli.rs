use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn binary() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mdlit"));
    cmd.env("NO_COLOR", "1");
    cmd
}

fn root_file(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn fixture_valid(name: &str) -> PathBuf {
    root_file(&format!("tests/fixtures/documents/valid/{name}"))
}

fn fixture_invalid(name: &str) -> PathBuf {
    root_file(&format!("tests/fixtures/documents/invalid/{name}"))
}

fn fixture_document(name: &str) -> PathBuf {
    let valid = fixture_valid(name);
    if valid.exists() {
        return valid;
    }
    let invalid = fixture_invalid(name);
    if invalid.exists() {
        return invalid;
    }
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
        .args(["emit", root_file("examples/basic.md").to_str().unwrap()])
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
            ])
            .output()
            .expect("run mdlit");

        assert!(output.status.success(), "{document}: {output:?}");
        if document == "root" {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                stderr,
                format!(
                    "warning[MDLIT101]: block `$unused` is unreachable from the explicit `python` root and will be skipped\n  ┌─ {}:1:1\n  │\n1 │ ```python $unused\n  │ ^^^^^^^^^^^^^^^^^ unused block\n2 │ unused = True\n\n",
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
        .args(["emit", fixture_document("once-unused.md").to_str().unwrap()])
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
            "warning[MDLIT101]: include-once block `$unused` is unused and will be skipped\n  ┌─ {}:1:1\n  │\n1 │ ```python $[unused]\n  │ ^^^^^^^^^^^^^^^^^^^ unused block\n2 │ unused = True\n\n",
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
        .args(["emit", root_file("examples/basic.md").to_str().unwrap()])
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
        .args(["emit", root_file("examples/pytest.md").to_str().unwrap()])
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
    assert!(String::from_utf8_lossy(&unreadable.stderr).contains("could not read"));

    let invalid = binary().args(["check"]).output().expect("run mdlit");
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("required arguments"));
}

// --- New language-neutral output tests ---

#[test]
fn inferred_single_language_emits_to_stdout() {
    let output = binary()
        .args([
            "emit",
            fixture_document("inferred-single.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("inferred-single.py")).expect("read fixture")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn multi_language_without_o_is_an_error() {
    let output = binary()
        .args([
            "emit",
            fixture_document("multi-language.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("MDLIT012"), "stderr: {stderr}");
    assert!(stderr.contains("multiple languages"), "stderr: {stderr}");
}

#[test]
fn multi_language_with_o_writes_per_language_files() {
    let temp = std::env::temp_dir().join(format!("mdlit-multi-{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("create temp dir");
    let basename = temp.join("output");

    let output = binary()
        .args([
            "emit",
            fixture_document("multi-language.md").to_str().unwrap(),
            "-o",
            basename.to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "stdout should be empty with -o");

    let python_path = temp.join("output.py");
    let rust_path = temp.join("output.rs");
    assert!(python_path.exists(), "expected {python_path:?}");
    assert!(rust_path.exists(), "expected {rust_path:?}");
    assert_eq!(
        std::fs::read(&python_path).expect("read python"),
        std::fs::read(fixture_expected("multi-language-python.py")).expect("read fixture")
    );
    assert_eq!(
        std::fs::read(&rust_path).expect("read rust"),
        std::fs::read(fixture_expected("multi-language-rust.rs")).expect("read fixture")
    );

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn unknown_language_emits_to_stdout() {
    let output = binary()
        .args([
            "emit",
            fixture_document("unknown-language.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("unknown-language.lua")).expect("read fixture")
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("warning[MDLIT102]"), "stderr: {stderr}");
    assert!(
        stderr.contains("unrecognized language tag `lua`"),
        "stderr: {stderr}"
    );
}

#[test]
fn unrecognized_language_warns_and_fails_when_denied() {
    let check = binary()
        .args([
            "check",
            fixture_document("unrecognized-language.md")
                .to_str()
                .unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(check.status.success());
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(stderr.contains("warning[MDLIT102]: unrecognized language tag `custom-dsl`"));

    let denied = binary()
        .args([
            "check",
            fixture_document("unrecognized-language.md")
                .to_str()
                .unwrap(),
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");

    assert!(!denied.status.success());
    let denied_stderr = String::from_utf8_lossy(&denied.stderr);
    assert!(denied_stderr.contains("MDLIT102"));
}

#[test]
fn wc_example_emits_c_source() {
    let output = binary()
        .args([
            "emit",
            root_file("examples/external-converted/wc.md")
                .to_str()
                .unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // Verify it's non-empty C code with some expected content
    let source = String::from_utf8(output.stdout).expect("UTF-8 source");
    assert!(source.contains("#include <stdio.h>"));
    assert!(source.contains("main("));
    assert!(source.contains("wc_print("));
}

#[test]
fn o_with_no_basename_uses_file_stem() {
    let temp = std::env::temp_dir().join(format!("mdlit-stem-{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("create temp dir");

    // Copy the fixture to a temp location so we can control the stem
    let source_path = temp.join("my_script.md");
    std::fs::copy(fixture_document("inferred-single.md"), &source_path).expect("copy fixture");

    let output = binary()
        .args(["emit", source_path.to_str().unwrap(), "-o"])
        .output()
        .expect("run mdlit");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());

    let expected_output = temp.join("my_script.py");
    assert!(expected_output.exists(), "expected {expected_output:?}");
    assert_eq!(
        std::fs::read(&expected_output).expect("read output"),
        std::fs::read(fixture_expected("inferred-single.py")).expect("read fixture")
    );

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn run_command_is_removed() {
    let output = binary()
        .args(["run", root_file("examples/basic.md").to_str().unwrap()])
        .output()
        .expect("run mdlit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown command"), "stderr: {stderr}");
}

#[test]
fn mixed_roots_python_emits_with_warning() {
    // mixed-roots.md has a Python $[*] root and a Rust block.
    // Multi-language => requires -o, but the Python root makes it special.
    // Actually, mixed-roots has python $[*] and rust $rust_main, so two languages.
    // With -o it should produce both files.
    let temp = std::env::temp_dir().join(format!("mdlit-mixr-{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("create temp dir");
    let basename = temp.join("mixed");

    let output = binary()
        .args([
            "emit",
            fixture_document("mixed-roots.md").to_str().unwrap(),
            "-o",
            basename.to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let python_path = temp.join("mixed.py");
    let rust_path = temp.join("mixed.rs");
    assert!(python_path.exists(), "expected {python_path:?}");
    assert!(rust_path.exists(), "expected {rust_path:?}");
    assert_eq!(
        std::fs::read_to_string(&python_path).expect("read python"),
        "print('python')\n"
    );
    assert_eq!(
        std::fs::read_to_string(&rust_path).expect("read rust"),
        std::fs::read_to_string(fixture_expected("mixed-roots-rust.rs")).expect("read fixture")
    );

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn toml_metadata_fixture_has_golden_output() {
    let output = binary()
        .args([
            "emit",
            fixture_document("toml-metadata.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("toml-metadata.py")).expect("read fixture")
    );
}

#[test]
fn invalid_toml_fixtures_are_rejected() {
    for document in [
        "toml-missing-id",
        "toml-sep-without-append",
        "toml-root-extension",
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

        assert!(!output.status.success(), "{document} should fail");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("MDLIT001"),
            "{document} should report MDLIT001, got: {stderr}"
        );
    }
}

#[test]
fn unknown_toml_fields_warn_and_fail_when_denied() {
    // Normal emit succeeds with warning on stderr
    let output = binary()
        .args([
            "emit",
            fixture_document("toml-unknown-field.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("toml-unknown-field.py")).expect("read fixture")
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning[MDLIT103]"),
        "expected MDLIT103 warning, got: {stderr}"
    );

    // With --deny-warnings, check fails
    let denied_check = binary()
        .args([
            "check",
            fixture_document("toml-unknown-field.md").to_str().unwrap(),
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");

    assert!(!denied_check.status.success());
    assert!(denied_check.stdout.is_empty());
    assert!(String::from_utf8_lossy(&denied_check.stderr).contains("warning denied"));

    // With --deny-warnings, emit fails without stdout
    let denied_emit = binary()
        .args([
            "emit",
            fixture_document("toml-unknown-field.md").to_str().unwrap(),
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");

    assert!(!denied_emit.status.success());
    assert!(denied_emit.stdout.is_empty());
    assert!(String::from_utf8_lossy(&denied_emit.stderr).contains("warning denied"));
}

#[test]
fn mixed_markup_fixture_has_golden_output() {
    let output = binary()
        .args([
            "emit",
            fixture_document("mixed-markup.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        std::fs::read(fixture_expected("mixed-markup.py")).expect("read fixture")
    );
}

#[test]
fn list_warnings_lists_warning_codes_and_exits_cleanly() {
    let output = binary()
        .args(["--list-warnings"])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Warning diagnostic codes:"));
    assert!(stdout.contains("MDLIT101:"));
    assert!(stdout.contains("MDLIT102:"));
    assert!(stdout.contains("MDLIT103:"));
    // Errors should not appear in warning list
    assert!(!stdout.contains("MDLIT001:"));
}

#[test]
fn list_diagnostics_lists_all_codes_and_exits_cleanly() {
    let output = binary()
        .args(["--list-diagnostics"])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Diagnostic codes:"));
    assert!(stdout.contains("MDLIT001 [error]:"));
    assert!(stdout.contains("MDLIT101 [warning]:"));
    assert!(stdout.contains("MDLIT102 [warning]:"));
    assert!(stdout.contains("MDLIT103 [warning]:"));
}

#[test]
fn short_h_and_long_help_work_at_top_and_subcommand_levels() {
    // Top-level -h
    let short_help = binary().args(["-h"]).output().expect("run mdlit");
    assert!(short_help.status.success());
    let short_out = String::from_utf8_lossy(&short_help.stdout);
    assert!(short_out.contains("Usage:"));

    // Top-level --help
    let long_help = binary().args(["--help"]).output().expect("run mdlit");
    assert!(long_help.status.success());
    let long_out = String::from_utf8_lossy(&long_help.stdout);
    assert!(long_out.contains("Usage:"));
    assert!(long_out.contains("Languages are inferred from named blocks"));

    // Subcommand emit --help
    let emit_help = binary()
        .args(["emit", "--help"])
        .output()
        .expect("run mdlit");
    assert!(emit_help.status.success());
    let emit_out = String::from_utf8_lossy(&emit_help.stdout);
    assert!(emit_out.contains("Write output to file(s) with canonical language suffixes"));
}

#[test]
fn no_diagnostic_spans_omits_excerpts_and_outputs_concise_diagnostics() {
    // 1. Emit warning with --no-diagnostic-spans
    let concise_warn = binary()
        .args([
            "emit",
            fixture_document("once-unused.md").to_str().unwrap(),
            "--no-diagnostic-spans",
        ])
        .output()
        .expect("run mdlit");

    assert!(concise_warn.status.success());
    assert_eq!(
        String::from_utf8_lossy(&concise_warn.stderr),
        format!(
            "{}:1:1: warning[MDLIT101]: include-once block `$unused` is unused and will be skipped\n",
            fixture_document("once-unused.md").display()
        )
    );

    // 2. Check failure with --no-diagnostic-spans (includes related note)
    let concise_err = binary()
        .args([
            "check",
            fixture_document("duplicate-id.md").to_str().unwrap(),
            "--no-diagnostic-spans",
        ])
        .output()
        .expect("run mdlit");

    assert!(!concise_err.status.success());
    assert_eq!(
        String::from_utf8_lossy(&concise_err.stderr),
        format!(
            "{}:5:1: error[MDLIT003]: duplicate block ID `$same` for language `python`\n",
            fixture_document("duplicate-id.md").display()
        )
    );

    // 3. Default check produces verbose ASCII excerpts for primary and related spans
    let verbose_err = binary()
        .args([
            "check",
            fixture_document("duplicate-id.md").to_str().unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(!verbose_err.status.success());
    let verbose_stderr = String::from_utf8_lossy(&verbose_err.stderr);
    assert_eq!(
        verbose_stderr,
        format!(
            "error[MDLIT003]: duplicate block ID `$same` for language `python`\n  ┌─ {}:5:1\n  │\n1 │ ```python $same\n  │ --------------- the first base declaration is here\n2 │ one = 1\n3 │ ```\n4 │ \n5 │ ```python $same\n  │ ^^^^^^^^^^^^^^^ ID re-declared here\n6 │ two = 2\n\n",
            fixture_document("duplicate-id.md").display()
        )
    );
}

#[test]
fn explain_shows_details_for_valid_code() {
    let output = binary()
        .args(["explain", "MDLIT003"])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("# MDLIT003: Duplicate Block ID [error]"));
    assert!(stdout.contains("## Rationale"));
    assert!(stdout.contains("## Erroneous Markdown Example"));
    assert!(stdout.contains("```python $same"));
    assert!(stdout.contains("## Remediation"));
}

#[test]
fn explain_case_insensitive_and_alternate_queries() {
    let canonical = binary()
        .args(["explain", "MDLIT003"])
        .output()
        .expect("run mdlit");
    let canonical_stdout = String::from_utf8_lossy(&canonical.stdout);

    for query in ["mdlit003", "3", "003", "duplicate-id", "DuplicateId"] {
        let output = binary()
            .args(["explain", query])
            .output()
            .expect("run mdlit");
        assert!(output.status.success(), "query: {query}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            canonical_stdout,
            "query: {query}"
        );
    }

    // Also test --explain flag syntax
    let flag_output = binary()
        .args(["--explain", "MDLIT003"])
        .output()
        .expect("run mdlit");
    assert!(flag_output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&flag_output.stdout),
        canonical_stdout
    );
}

#[test]
fn explain_shows_warning_severity() {
    let output = binary()
        .args(["explain", "MDLIT103"])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("# MDLIT103: Unknown Metadata Field [warning]"));
    assert!(stdout.contains("## Erroneous Markdown Example"));
}

#[test]
fn explain_rejects_unknown_code() {
    let output = binary()
        .args(["explain", "UNKNOWN_CODE"])
        .output()
        .expect("run mdlit");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error: unknown diagnostic code 'UNKNOWN_CODE'. Use --list-diagnostics to see available codes."));
}

#[test]
fn explain_all_codes_succeed_via_cli() {
    for code in mdlit_core::DiagnosticCode::ALL {
        let output = binary()
            .args(["explain", code.as_str()])
            .output()
            .expect("run mdlit");
        assert!(output.status.success(), "failed on {}", code.as_str());
        assert!(
            output.stderr.is_empty(),
            "unexpected stderr on {}",
            code.as_str()
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(code.as_str()));
        assert!(stdout.contains("## Rationale"));
        assert!(stdout.contains("## Remediation"));
    }
}

#[test]
fn emit_uses_frontmatter_output_destination() {
    let temp = std::env::temp_dir().join(format!("mdlit-fm-dest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("create temp dir");

    let target = temp.join("frontmatter_target.py");
    let doc_path = temp.join("doc.md");
    let doc_content = format!(
        "---\ntitle: Dynamic\nmdlit:\n  output: {}\n---\n\n```python $main\nprint(\"auto-dest\")\n```\n",
        target.display()
    );
    std::fs::write(&doc_path, doc_content).expect("write doc");

    let output = binary()
        .args(["emit", doc_path.to_str().unwrap()])
        .output()
        .expect("run mdlit");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&target).expect("read emitted file"),
        "print(\"auto-dest\")\n"
    );
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn check_warns_on_malformed_frontmatter_and_fails_when_denied() {
    let check = binary()
        .args([
            "check",
            fixture_document("frontmatter-malformed.md")
                .to_str()
                .unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(check.status.success());
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(stderr.contains("warning[MDLIT104]:"), "stderr: {stderr}");

    let denied = binary()
        .args([
            "check",
            fixture_document("frontmatter-malformed.md")
                .to_str()
                .unwrap(),
            "--deny-warnings",
        ])
        .output()
        .expect("run mdlit");

    assert!(!denied.status.success());
    let denied_stderr = String::from_utf8_lossy(&denied.stderr);
    assert!(denied_stderr.contains("MDLIT104"));
}

#[test]
fn check_respects_document_deny_warnings() {
    let check = binary()
        .args([
            "check",
            fixture_document("frontmatter-unknown-field.md")
                .to_str()
                .unwrap(),
        ])
        .output()
        .expect("run mdlit");

    assert!(
        !check.status.success(),
        "should fail because deny_warnings is true in frontmatter"
    );
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(
        stderr.contains("error[MDLIT105]: warning denied: unknown field"),
        "stderr: {stderr}"
    );
}

#[test]
fn frontmatter_custom_extension_suppresses_unrecognized_language_warning() {
    let temp = std::env::temp_dir().join(format!("mdlit-fm-cust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("create temp dir");

    let doc_path = temp.join("custom.md");
    let doc_content = r#"---
mdlit:
  extensions:
    my_dsl: .mydsl
---

```my_dsl $main
entrypoint
```
"#;
    std::fs::write(&doc_path, doc_content).expect("write doc");

    let output = binary()
        .args(["emit", doc_path.to_str().unwrap()])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("MDLIT102"),
        "MDLIT102 should be suppressed: {stderr}"
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "entrypoint\n");
    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn frontmatter_diagnostic_spans_false_omits_snippets_and_carets() {
    let temp = std::env::temp_dir().join(format!("mdlit-fm-spans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("create temp dir");

    let doc_path = temp.join("no_spans.md");
    let doc_content = r#"---
mdlit:
  diagnostic_spans: false
---

```python $[unused]
x = 1
```

```python $main
print("hello")
```
"#;
    std::fs::write(&doc_path, doc_content).expect("write doc");

    let output = binary()
        .args(["emit", doc_path.to_str().unwrap()])
        .output()
        .expect("run mdlit");

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("warning[MDLIT101]"), "stderr: {stderr}");
    // Verify it is concise single-line (contains path:line:col but NO caret line or gutter '|')
    assert!(!stderr.contains('|'), "should not contain gutter: {stderr}");
    assert!(!stderr.contains('^'), "should not contain caret: {stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "print(\"hello\")\n"
    );
    let _ = std::fs::remove_dir_all(&temp);
}
