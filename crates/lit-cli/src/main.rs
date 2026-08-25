use std::env;
use std::fs;
use std::process::ExitCode;

use lit_core::{
    canonical_language, emit_document, parse_document, validate_document, Diagnostic,
    DiagnosticCode, LitError, Severity,
};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

fn run(arguments: Vec<String>) -> Result<(), LitError> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(usage_error("missing command"));
    };

    match command {
        "check" => {
            if arguments.len() != 2 {
                return Err(usage_error("usage: lit check FILE"));
            }
            let path = &arguments[1];
            let source = read_source(path)?;
            let document = parse_document(path, &source)?;
            let report = validate_document(&document)?;
            print_warnings(&report.warnings);
            Ok(())
        }
        "emit" => {
            let (path, language) = parse_emit_arguments(&arguments[1..])?;
            let source = read_source(&path)?;
            let document = parse_document(&path, &source)?;
            let language = canonical_language(&language);
            if language != "python" {
                return Err(LitError::from_diagnostic(Diagnostic::without_location(
                    Severity::Error,
                    DiagnosticCode::UnsupportedLanguage,
                    format!(
                        "no output backend is available for language `{language}`; v1 supports `python`"
                    ),
                )));
            }
            let resolution = emit_document(&document, &language)?;
            print_warnings(&resolution.warnings);
            print!("{}", resolution.source);
            Ok(())
        }
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            Ok(())
        }
        _ => Err(usage_error(&format!("unknown command `{command}`"))),
    }
}

fn parse_emit_arguments(arguments: &[String]) -> Result<(String, String), LitError> {
    let Some(path) = arguments.first().cloned() else {
        return Err(usage_error("usage: lit emit FILE --language LANGUAGE"));
    };
    let mut language = None;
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
            option if option.starts_with('-') => {
                return Err(usage_error(&format!("unknown option `{option}`")));
            }
            _ => return Err(usage_error("only --language may follow FILE")),
        }
    }
    let Some(language) = language else {
        return Err(usage_error("emit requires --language LANGUAGE"));
    };
    Ok((path, language))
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
    "Usage:\n  lit check FILE\n  lit emit FILE --language LANGUAGE\n\nThe v1 CLI validates and emits Python source. Generated source is written to stdout."
}
