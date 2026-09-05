pub mod config;
mod diagnostics;
mod parse;
mod resolve;

pub use config::{MdlitConfig, MdlitConfigBuilder};

pub use diagnostics::{
    emit_diagnostic_to_stderr, emit_error_to_stderr, Diagnostic, DiagnosticCode, LitError,
    Location, RelatedLocation, Severity, Span,
};
pub use parse::{canonical_language, parse_document, Block, BlockRole, Document, Reference};
pub use resolve::{
    emit_document, is_known_language, is_recognized_language, language_suffix, plan_all_outputs,
    validate_document, LanguageOutput, Resolution, ValidationReport,
};
