#[cfg(feature = "build")]
pub mod build;
pub mod config;
mod diagnostics;
mod parse;
mod resolve;

#[cfg(feature = "build")]
pub use build::{BuildError, register_literate_modules};
pub use config::{MdlitConfig, MdlitConfigBuilder};

pub use diagnostics::{
    Diagnostic, DiagnosticCode, LitError, Location, RelatedLocation, Severity, Span,
    emit_diagnostic_to_stderr, emit_error_to_stderr,
};
pub use parse::{Block, BlockRole, Document, Reference, canonical_language, parse_document};
pub use resolve::{
    LanguageOutput, Resolution, ValidationReport, emit_document, is_known_language,
    is_recognized_language, language_suffix, plan_all_outputs, validate_document,
};
