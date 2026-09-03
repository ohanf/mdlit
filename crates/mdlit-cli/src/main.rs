use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use mdlit_core::{
    parse_document, plan_all_outputs, validate_document, Diagnostic, DiagnosticCode, LitError,
    Severity,
};

#[derive(Parser, Debug)]
#[command(
    name = "mdlit",
    about = "Literate programming tool for Markdown",
    long_about = "mdlit validates and emits source code from Markdown documents with embedded code blocks.\n\nLanguages are inferred from named blocks. With one language, generated source is written to stdout. With multiple languages or -o, one file per language is written using canonical suffixes (e.g. .py, .rs). Diagnostics go to stderr.",
    version
)]
struct Cli {
    #[arg(
        long = "list-warnings",
        help = "List warning diagnostic codes and exit",
        long_help = "List all warning diagnostic codes with their codes and descriptions, then exit cleanly."
    )]
    list_warnings: bool,

    #[arg(
        long = "list-diagnostics",
        help = "List all diagnostic codes and exit",
        long_help = "List all diagnostic codes (errors and warnings) with their codes, default severities, and descriptions, then exit cleanly."
    )]
    list_diagnostics: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(
        about = "Validate a Markdown document without emitting source",
        long_about = "Parse the document and validate every named block and reference, detecting duplicate IDs, missing targets, cycles, malformed syntax, ambiguous roots, and invalid single-use references."
    )]
    Check(CheckArgs),

    #[command(
        about = "Emit source code from a Markdown document",
        long_about = "Infer language-specific output streams or aggregate streams, expand macros, validate include-once references, and write source to stdout or files."
    )]
    Emit(EmitArgs),
}

#[derive(Args, Debug)]
struct CheckArgs {
    #[arg(value_name = "FILE", help = "Markdown document to check")]
    path: String,

    #[arg(
        long = "deny-warnings",
        help = "Treat warnings as errors",
        long_help = "Treat all warnings as fatal errors and return a non-zero exit status."
    )]
    deny_warnings: bool,
}

#[derive(Args, Debug)]
struct EmitArgs {
    #[arg(value_name = "FILE", help = "Markdown document to emit")]
    path: String,

    #[arg(
        short = 'o',
        long = "output",
        num_args = 0..=1,
        default_missing_value = "",
        value_name = "BASENAME",
        help = "Write output to file(s) with canonical language suffixes",
        long_help = "Write output to file(s) with canonical language suffixes (e.g. .py, .rs). If BASENAME is omitted, uses the Markdown file stem."
    )]
    output: Option<String>,

    #[arg(
        long = "deny-warnings",
        help = "Treat warnings as errors",
        long_help = "Treat all warnings as fatal errors and return a non-zero exit status without writing output."
    )]
    deny_warnings: bool,
}

fn main() -> ExitCode {
    match run(env::args().collect()) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}

fn run(arguments: Vec<String>) -> Result<ExitCode, LitError> {
    let cli = match Cli::try_parse_from(&arguments) {
        Ok(cli) => cli,
        Err(err) => {
            if err.kind() == clap::error::ErrorKind::DisplayHelp
                || err.kind() == clap::error::ErrorKind::DisplayVersion
            {
                print!("{err}");
                return Ok(ExitCode::SUCCESS);
            }
            let msg = err.to_string();
            let formatted = if err.kind() == clap::error::ErrorKind::InvalidSubcommand {
                format!("unknown command\n\n{msg}")
            } else {
                msg
            };
            return Err(LitError::from_diagnostic(Diagnostic::without_location(
                Severity::Error,
                DiagnosticCode::InvalidArguments,
                formatted,
            )));
        }
    };

    if cli.list_warnings {
        print_warnings_list();
        return Ok(ExitCode::SUCCESS);
    }

    if cli.list_diagnostics {
        print_diagnostics_list();
        return Ok(ExitCode::SUCCESS);
    }

    let Some(command) = cli.command else {
        return Err(usage_error("missing command"));
    };

    match command {
        Commands::Check(args) => {
            let source = read_source(&args.path)?;
            let document = parse_document(&args.path, &source)?;
            let report = validate_document(&document)?;
            if args.deny_warnings && !report.warnings.is_empty() {
                return Err(warnings_as_errors(&report.warnings));
            }
            print_warnings(&report.warnings);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Emit(args) => {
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
                            PathBuf::from(&filename)
                        } else {
                            dir.join(&filename)
                        }
                    } else {
                        PathBuf::from(&filename)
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
    }
}

fn print_warnings_list() {
    println!("Warning diagnostic codes:");
    for code in DiagnosticCode::ALL {
        if code.is_warning_by_default() {
            println!("  {}: {}", code.as_str(), code.description());
        }
    }
}

fn print_diagnostics_list() {
    println!("Diagnostic codes:");
    for code in DiagnosticCode::ALL {
        let severity = if code.is_warning_by_default() {
            "warning"
        } else {
            "error"
        };
        println!("  {} [{severity}]: {}", code.as_str(), code.description());
    }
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
