use std::env;
use std::fs;
use std::path::Path;

use mdlit_core::{
    parse_document, plan_all_outputs, validate_document, Diagnostic, DiagnosticCode, LitError,
    Severity,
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

use std::process::ExitCode;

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
            let args = parse_emit_arguments(&arguments[1..])?;
            let source = read_source(&args.path)?;
            let document = parse_document(&args.path, &source)?;

            if let Some(ref output_basename) = args.output {
                // -o mode: write one file per language
                let outputs = plan_all_outputs(&document)?;
                if outputs.is_empty() {
                    return Err(LitError::from_diagnostic(Diagnostic::without_location(
                        Severity::Error,
                        DiagnosticCode::NoOutput,
                        "document has no named blocks to emit",
                    )));
                }

                let base_path = if output_basename.is_empty() {
                    Path::new(&args.path).with_extension("")
                } else {
                    Path::new(output_basename).to_path_buf()
                };

                let mut all_warnings = Vec::new();
                for output in &outputs {
                    all_warnings.extend(output.warnings.iter().cloned());
                }

                if args.deny_warnings && !all_warnings.is_empty() {
                    return Err(warnings_as_errors(&all_warnings));
                }
                print_warnings(&all_warnings);

                let parent = base_path.parent();
                let stem = base_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("output");

                for output in &outputs {
                    let filename = format!("{}{}", stem, output.suffix);
                    let out_path = if let Some(dir) = parent {
                        if dir.as_os_str().is_empty() {
                            std::path::PathBuf::from(&filename)
                        } else {
                            dir.join(&filename)
                        }
                    } else {
                        std::path::PathBuf::from(&filename)
                    };
                    fs::write(&out_path, &output.source).map_err(|error| {
                        LitError::from_diagnostic(Diagnostic::without_location(
                            Severity::Error,
                            DiagnosticCode::Io,
                            format!("could not write `{}`: {error}", out_path.display()),
                        ))
                    })?;
                }
                Ok(ExitCode::SUCCESS)
            } else {
                // stdout mode: must be exactly one language
                let outputs = plan_all_outputs(&document)?;
                if outputs.is_empty() {
                    return Err(LitError::from_diagnostic(Diagnostic::without_location(
                        Severity::Error,
                        DiagnosticCode::NoOutput,
                        "document has no named blocks to emit",
                    )));
                }
                if outputs.len() > 1 {
                    let langs: Vec<_> = outputs.iter().map(|o| o.language.as_str()).collect();
                    return Err(LitError::from_diagnostic(Diagnostic::without_location(
                        Severity::Error,
                        DiagnosticCode::MultipleOutputs,
                        format!(
                            "document contains multiple languages ({}); use -o to write one file per language",
                            langs.join(", ")
                        ),
                    )));
                }
                let output = &outputs[0];
                if args.deny_warnings && !output.warnings.is_empty() {
                    return Err(warnings_as_errors(&output.warnings));
                }
                print_warnings(&output.warnings);
                print!("{}", output.source);
                Ok(ExitCode::SUCCESS)
            }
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

struct EmitArguments {
    path: String,
    output: Option<String>,
    deny_warnings: bool,
}

fn parse_emit_arguments(arguments: &[String]) -> Result<EmitArguments, LitError> {
    let Some(path) = arguments.first().cloned() else {
        return Err(usage_error(
            "usage: mdlit emit FILE [-o [BASENAME]] [--deny-warnings]",
        ));
    };
    let mut output: Option<String> = None;
    let mut output_set = false;
    let mut deny_warnings = false;
    let mut index = 1;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "-o" => {
                if output_set {
                    return Err(usage_error("-o may be supplied only once"));
                }
                output_set = true;
                // -o may optionally take a value (the next arg, if it doesn't start with -)
                if index + 1 < arguments.len() && !arguments[index + 1].starts_with('-') {
                    output = Some(arguments[index + 1].clone());
                    index += 2;
                } else {
                    // -o with no value: use the markdown file stem
                    output = Some(String::new());
                    index += 1;
                }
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
            _ => return Err(usage_error("unexpected positional argument after FILE")),
        }
    }
    Ok(EmitArguments {
        path,
        output,
        deny_warnings,
    })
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
    "Usage:\n  mdlit check FILE [--deny-warnings]\n  mdlit emit FILE [-o [BASENAME]] [--deny-warnings]\n\nThe CLI validates and emits source from Markdown. Languages are inferred from\nnamed blocks. With one language, generated source is written to stdout. With\nmultiple languages or -o, one file per language is written using canonical\nsuffixes (e.g. .py, .rs). Diagnostics go to stderr."
}
