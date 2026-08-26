use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use mdlit_core::{
    canonical_language, emit_document, parse_document, validate_document, Diagnostic,
    DiagnosticCode, LitError, Severity,
};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

fn run(arguments: Vec<String>) -> Result<ExitCode, LitError> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(usage_error("missing command"));
    };

    match command {
        "check" => {
            let (path, deny_warnings) = parse_check_arguments(&arguments[1..])?;
            let source = read_source(&path)?;
            let document = parse_document(&path, &source)?;
            let report = validate_document(&document)?;
            if deny_warnings && !report.warnings.is_empty() {
                return Err(warnings_as_errors(&report.warnings));
            }
            print_warnings(&report.warnings);
            Ok(ExitCode::SUCCESS)
        }
        "emit" => {
            let (path, language, deny_warnings) = parse_emit_arguments(&arguments[1..])?;
            let source = read_source(&path)?;
            let document = parse_document(&path, &source)?;
            let language = require_python_language(&language)?;
            let resolution = emit_document(&document, &language)?;
            if deny_warnings && !resolution.warnings.is_empty() {
                return Err(warnings_as_errors(&resolution.warnings));
            }
            print_warnings(&resolution.warnings);
            print!("{}", resolution.source);
            Ok(ExitCode::SUCCESS)
        }
        "run" => {
            let arguments = parse_run_arguments(&arguments[1..])?;
            let source = read_source(&arguments.path)?;
            let document = parse_document(&arguments.path, &source)?;
            let language = require_python_language(&arguments.language)?;
            let resolution = emit_document(&document, &language)?;
            print_warnings(&resolution.warnings);
            run_source(
                &arguments.interpreter,
                arguments.cwd.as_deref(),
                &resolution.source,
            )
        }
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(usage_error(&format!("unknown command `{command}`"))),
    }
}

fn parse_check_arguments(arguments: &[String]) -> Result<(String, bool), LitError> {
    let Some(path) = arguments.first().cloned() else {
        return Err(usage_error("usage: mdlit check FILE [--deny-warnings]"));
    };
    let mut deny_warnings = false;
    for option in &arguments[1..] {
        if option == "--deny-warnings" && !deny_warnings {
            deny_warnings = true;
        } else {
            return Err(usage_error(&format!(
                "unknown or repeated option `{option}`"
            )));
        }
    }
    Ok((path, deny_warnings))
}

fn parse_emit_arguments(arguments: &[String]) -> Result<(String, String, bool), LitError> {
    let Some(path) = arguments.first().cloned() else {
        return Err(usage_error("usage: mdlit emit FILE --language LANGUAGE"));
    };
    let mut language = None;
    let mut deny_warnings = false;
    let mut index = 1;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--language" => {
                if language.is_some() || index + 1 >= arguments.len() {
                    return Err(usage_error("--language requires one value"));
                }
                language = Some(arguments[index + 1].clone());
                index += 2;
            }
            "--deny-warnings" => {
                if deny_warnings {
                    return Err(usage_error("--deny-warnings may be supplied only once"));
                }
                deny_warnings = true;
                index += 1;
            }
            option if option.starts_with('-') => {
                return Err(usage_error(&format!("unknown option `{option}`")));
            }
            _ => return Err(usage_error("only --language may follow FILE")),
        }
    }
    let Some(language) = language else {
        return Err(usage_error("emit requires --language LANGUAGE"));
    };
    Ok((path, language, deny_warnings))
}

struct RunArguments {
    path: String,
    language: String,
    interpreter: String,
    cwd: Option<String>,
}

fn parse_run_arguments(arguments: &[String]) -> Result<RunArguments, LitError> {
    let Some(path) = arguments.first().cloned() else {
        return Err(usage_error(
            "usage: mdlit run FILE [--language LANGUAGE] [--interpreter COMMAND] [--cwd DIRECTORY]",
        ));
    };
    let mut language = "python".to_string();
    let mut interpreter = "python3".to_string();
    let mut cwd = None;
    let mut language_set = false;
    let mut interpreter_set = false;
    let mut cwd_set = false;
    let mut index = 1;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--language" => {
                if language_set || index + 1 >= arguments.len() {
                    return Err(usage_error(
                        "--language requires one value and may be supplied only once",
                    ));
                }
                language = arguments[index + 1].clone();
                language_set = true;
                index += 2;
            }
            "--interpreter" => {
                if interpreter_set || index + 1 >= arguments.len() {
                    return Err(usage_error(
                        "--interpreter requires one value and may be supplied only once",
                    ));
                }
                interpreter = arguments[index + 1].clone();
                interpreter_set = true;
                index += 2;
            }
            "--cwd" => {
                if cwd_set || index + 1 >= arguments.len() {
                    return Err(usage_error(
                        "--cwd requires one value and may be supplied only once",
                    ));
                }
                cwd = Some(arguments[index + 1].clone());
                cwd_set = true;
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(usage_error(&format!("unknown option `{option}`")));
            }
            _ => {
                return Err(usage_error(
                    "only --language, --interpreter, and --cwd may follow FILE",
                ));
            }
        }
    }
    Ok(RunArguments {
        path,
        language,
        interpreter,
        cwd,
    })
}

fn require_python_language(language: &str) -> Result<String, LitError> {
    let language = canonical_language(language);
    if language != "python" {
        return Err(LitError::from_diagnostic(Diagnostic::without_location(
            Severity::Error,
            DiagnosticCode::UnsupportedLanguage,
            format!(
                "no output backend is available for language `{language}`; v1 supports `python`"
            ),
        )));
    }
    Ok(language)
}

fn run_source(interpreter: &str, cwd: Option<&str>, source: &str) -> Result<ExitCode, LitError> {
    let mut command = Command::new(interpreter);
    command.stdin(Stdio::piped());
    command.stdout(Stdio::inherit());
    command.stderr(Stdio::inherit());
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = command.spawn().map_err(|error| {
        execution_error(format!(
            "could not start interpreter `{interpreter}`: {error}"
        ))
    })?;

    if let Some(mut stdin) = child.stdin.take() {
        if let Err(error) = stdin.write_all(source.as_bytes()) {
            let status = child.wait().map_err(|wait_error| {
                execution_error(format!(
                    "could not wait for interpreter `{interpreter}` after a pipe error: {wait_error}"
                ))
            })?;
            if status.code().is_some() {
                return Ok(exit_code(status));
            }
            return Err(execution_error(format!(
                "could not send generated source to `{interpreter}`: {error}"
            )));
        }
    }

    let status = child.wait().map_err(|error| {
        execution_error(format!(
            "could not wait for interpreter `{interpreter}`: {error}"
        ))
    })?;
    Ok(exit_code(status))
}

fn exit_code(status: std::process::ExitStatus) -> ExitCode {
    let code = status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(1);
    ExitCode::from(code)
}

fn execution_error(message: String) -> LitError {
    LitError::from_diagnostic(Diagnostic::without_location(
        Severity::Error,
        DiagnosticCode::Execution,
        message,
    ))
}

fn warnings_as_errors(warnings: &[Diagnostic]) -> LitError {
    let diagnostics = warnings
        .iter()
        .cloned()
        .map(|mut warning| {
            warning.severity = Severity::Error;
            warning.message = format!("warning denied: {}", warning.message);
            warning
        })
        .collect();
    LitError::new(diagnostics)
}

fn read_source(path: &str) -> Result<String, LitError> {
    fs::read_to_string(path).map_err(|error| {
        LitError::from_diagnostic(Diagnostic::without_location(
            Severity::Error,
            DiagnosticCode::Io,
            format!("could not read `{path}`: {error}"),
        ))
    })
}

fn print_warnings(warnings: &[Diagnostic]) {
    for warning in warnings {
        eprintln!("{warning}");
    }
}

fn usage_error(message: &str) -> LitError {
    LitError::from_diagnostic(Diagnostic::without_location(
        Severity::Error,
        DiagnosticCode::InvalidArguments,
        format!("{message}\n\n{}", usage()),
    ))
}

fn usage() -> &'static str {
    "Usage:\n  mdlit check FILE [--deny-warnings]\n  mdlit emit FILE --language LANGUAGE [--deny-warnings]\n  mdlit run FILE [--language LANGUAGE] [--interpreter COMMAND] [--cwd DIRECTORY]\n\nThe v1 CLI validates and emits Python source. Generated source is written to stdout; `run` pipes it to an interpreter (default: python3)."
}
