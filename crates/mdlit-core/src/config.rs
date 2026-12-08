use std::collections::BTreeMap;

#[cfg(feature = "frontmatter")]
use crate::diagnostics::DiagnosticCode;
use crate::diagnostics::{Diagnostic, Span};

/// Configuration options specified at the document level (via YAML frontmatter)
/// or at the project level (via `mdlit.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "frontmatter", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "frontmatter", serde(default))]
pub struct MdlitConfig {
    output: Option<String>,
    language: Option<String>,
    deny_warnings: Option<bool>,
    diagnostic_spans: Option<bool>,
    extensions: BTreeMap<String, String>,
    #[cfg_attr(
        feature = "frontmatter",
        serde(skip_serializing_if = "RustConfig::is_empty")
    )]
    rust: RustConfig,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "frontmatter", derive(serde::Serialize, serde::Deserialize))]
struct RustConfig {
    module_name: Option<String>,
    visibility: Option<String>,
}

#[cfg(feature = "frontmatter")]
impl RustConfig {
    fn is_empty(&self) -> bool {
        self.module_name.is_none() && self.visibility.is_none()
    }
}

impl MdlitConfig {
    /// Create a new builder for constructing an `MdlitConfig`.
    pub fn builder() -> MdlitConfigBuilder {
        MdlitConfigBuilder::default()
    }

    /// Target output file or destination directory.
    pub fn output(&self) -> Option<&str> {
        self.output.as_deref()
    }

    /// Target language filter / selection.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// Whether warnings should be denied / treated as errors, if specified.
    pub fn deny_warnings(&self) -> Option<bool> {
        self.deny_warnings
    }

    /// Whether warnings should be treated as fatal errors (defaults to `false`).
    pub fn should_deny_warnings(&self) -> bool {
        self.deny_warnings.unwrap_or(false)
    }

    /// Whether diagnostic excerpts and caret spans should be included, if specified.
    pub fn diagnostic_spans(&self) -> Option<bool> {
        self.diagnostic_spans
    }

    /// Whether diagnostic excerpts and caret spans should be displayed (defaults to `true`).
    pub fn show_spans(&self) -> bool {
        self.diagnostic_spans.unwrap_or(true)
    }

    /// Rust build-helper leaf module name override.
    pub fn rust_module_name(&self) -> Option<&str> {
        self.rust.module_name.as_deref()
    }

    /// Rust build-helper module visibility override.
    pub fn rust_visibility(&self) -> Option<&str> {
        self.rust.visibility.as_deref()
    }

    /// Custom language tag to file extension mappings.
    pub fn extensions(&self) -> &BTreeMap<String, String> {
        &self.extensions
    }

    /// Return the configured extension for a language tag, if any.
    pub fn extension_for(&self, language: &str) -> Option<&str> {
        self.extensions.get(language).map(String::as_str)
    }

    /// Check if a custom extension mapping exists for a language tag.
    pub fn has_extension(&self, language: &str) -> bool {
        self.extensions.contains_key(language)
    }

    /// Merges another configuration onto `self`. Values in `other` take precedence
    /// if they are specified (`Some`), and extensions are merged (with `other` taking precedence).
    pub fn merge(&mut self, other: MdlitConfig) {
        if other.output.is_some() {
            self.output = other.output;
        }
        if other.language.is_some() {
            self.language = other.language;
        }
        if other.deny_warnings.is_some() {
            self.deny_warnings = other.deny_warnings;
        }
        if other.diagnostic_spans.is_some() {
            self.diagnostic_spans = other.diagnostic_spans;
        }
        self.extensions.extend(other.extensions);
        if other.rust.module_name.is_some() {
            self.rust.module_name = other.rust.module_name;
        }
        if other.rust.visibility.is_some() {
            self.rust.visibility = other.rust.visibility;
        }
    }

    /// Merge another configuration onto `self` and return the updated struct.
    pub fn merged(mut self, other: MdlitConfig) -> Self {
        self.merge(other);
        self
    }
}

/// Builder for constructing an [`MdlitConfig`].
#[derive(Debug, Clone, Default)]
pub struct MdlitConfigBuilder {
    config: MdlitConfig,
}

impl MdlitConfigBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the target output file or destination directory.
    pub fn output(mut self, output: impl Into<String>) -> Self {
        self.config.output = Some(output.into());
        self
    }

    /// Set the target language filter.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.config.language = Some(language.into());
        self
    }

    /// Set whether warnings should be treated as fatal errors.
    pub fn deny_warnings(mut self, deny: bool) -> Self {
        self.config.deny_warnings = Some(deny);
        self
    }

    /// Set whether diagnostic excerpts and caret spans should be displayed.
    pub fn diagnostic_spans(mut self, spans: bool) -> Self {
        self.config.diagnostic_spans = Some(spans);
        self
    }

    /// Set the Rust build-helper leaf module name override.
    pub fn rust_module_name(mut self, name: impl Into<String>) -> Self {
        self.config.rust.module_name = Some(name.into());
        self
    }

    /// Set the Rust build-helper module visibility override.
    pub fn rust_visibility(mut self, visibility: impl Into<String>) -> Self {
        self.config.rust.visibility = Some(visibility.into());
        self
    }

    /// Add a custom language extension mapping. Suffix is normalized to ensure a leading dot.
    pub fn extension(mut self, language: impl Into<String>, suffix: impl Into<String>) -> Self {
        let mut s = suffix.into();
        if !s.starts_with('.') {
            s = format!(".{s}");
        }
        self.config.extensions.insert(language.into(), s);
        self
    }

    /// Add multiple custom language extension mappings.
    pub fn extensions<I, K, V>(mut self, extensions: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        for (lang, ext) in extensions {
            self = self.extension(lang, ext);
        }
        self
    }

    /// Build the configured [`MdlitConfig`].
    pub fn build(self) -> MdlitConfig {
        self.config
    }
}

impl From<MdlitConfig> for MdlitConfigBuilder {
    fn from(config: MdlitConfig) -> Self {
        Self { config }
    }
}

/// Parse YAML frontmatter text into an `MdlitConfig`, recording warnings for any issues.
#[cfg(feature = "frontmatter")]
pub fn parse_frontmatter(
    path: &str,
    yaml_text: &str,
    span: Span,
    warnings: &mut Vec<Diagnostic>,
) -> MdlitConfig {
    let parsed: yaml_serde::Value = match yaml_serde::from_str(yaml_text) {
        Ok(v) => v,
        Err(err) => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                format!("malformed YAML frontmatter: {err}"),
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mapping = match parsed {
        yaml_serde::Value::Mapping(m) => m,
        yaml_serde::Value::Null => return MdlitConfig::default(),
        _ => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                "frontmatter root must be a YAML mapping (dictionary)",
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mdlit_key = yaml_serde::Value::String("mdlit".to_string());
    let mdlit_val = match mapping.get(&mdlit_key) {
        Some(val) => val,
        None => return MdlitConfig::default(),
    };

    let mdlit_map = match mdlit_val {
        yaml_serde::Value::Mapping(m) => m,
        yaml_serde::Value::Null => return MdlitConfig::default(),
        _ => {
            warnings.push(Diagnostic::warning(
                DiagnosticCode::MalformedFrontmatter,
                "`mdlit` in frontmatter must be a mapping (dictionary)",
                path,
                span,
            ));
            return MdlitConfig::default();
        }
    };

    let mut builder = MdlitConfig::builder();

    for (k, v) in mdlit_map {
        let key_str = match k.as_str() {
            Some(s) => s,
            None => {
                warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "keys in `mdlit` frontmatter mapping must be strings",
                    path,
                    span,
                ));
                continue;
            }
        };

        match key_str {
            "output" => match v.as_str() {
                Some(s) => builder = builder.output(s),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `output` in `mdlit` frontmatter must be a string",
                    path,
                    span,
                )),
            },
            "language" => match v.as_str() {
                Some(s) => builder = builder.language(s),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `language` in `mdlit` frontmatter must be a string",
                    path,
                    span,
                )),
            },
            "deny_warnings" | "deny-warnings" => match v.as_bool() {
                Some(b) => builder = builder.deny_warnings(b),
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `deny_warnings` in `mdlit` frontmatter must be a boolean",
                    path,
                    span,
                )),
            },
            "diagnostic_spans" | "diagnostic-spans" | "show_spans" | "show-spans" => {
                match v.as_bool() {
                    Some(b) => builder = builder.diagnostic_spans(b),
                    None => warnings.push(Diagnostic::warning(
                        DiagnosticCode::MalformedFrontmatter,
                        "field `diagnostic_spans` in `mdlit` frontmatter must be a boolean",
                        path,
                        span,
                    )),
                }
            }
            "rust" => match v.as_mapping() {
                Some(rust_map) => {
                    for (rust_key, rust_value) in rust_map {
                        let Some(rust_key) = rust_key.as_str() else {
                            warnings.push(Diagnostic::warning(
                                DiagnosticCode::MalformedFrontmatter,
                                "keys in `rust` frontmatter mapping must be strings",
                                path,
                                span,
                            ));
                            continue;
                        };
                        match rust_key {
                            "module_name" => match rust_value.as_str() {
                                Some(name) => builder = builder.rust_module_name(name),
                                None => warnings.push(Diagnostic::warning(
                                    DiagnosticCode::MalformedFrontmatter,
                                    "field `module_name` in `mdlit.rust` frontmatter must be a string",
                                    path,
                                    span,
                                )),
                            },
                            "visibility" => match rust_value.as_str() {
                                Some(visibility) => builder = builder.rust_visibility(visibility),
                                None => warnings.push(Diagnostic::warning(
                                    DiagnosticCode::MalformedFrontmatter,
                                    "field `visibility` in `mdlit.rust` frontmatter must be a string",
                                    path,
                                    span,
                                )),
                            },
                            unknown => warnings.push(Diagnostic::warning(
                                DiagnosticCode::UnknownFrontmatterField,
                                format!("unknown field `{unknown}` in frontmatter `mdlit.rust` configuration"),
                                path,
                                span,
                            )),
                        }
                    }
                }
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `rust` in `mdlit` frontmatter must be a mapping",
                    path,
                    span,
                )),
            },
            "extensions" => match v.as_mapping() {
                Some(ext_map) => {
                    for (ext_k, ext_v) in ext_map {
                        let lang = ext_k.as_str();
                        let ext = ext_v.as_str();
                        match (lang, ext) {
                            (Some(l), Some(e)) => {
                                builder = builder.extension(l, e);
                            }
                            _ => {
                                warnings.push(Diagnostic::warning(
                                    DiagnosticCode::MalformedFrontmatter,
                                    "entries in `extensions` must be string language tags mapped to string suffixes",
                                    path,
                                    span,
                                ));
                            }
                        }
                    }
                }
                None => warnings.push(Diagnostic::warning(
                    DiagnosticCode::MalformedFrontmatter,
                    "field `extensions` in `mdlit` frontmatter must be a mapping",
                    path,
                    span,
                )),
            },
            unknown => {
                warnings.push(Diagnostic::warning(
                    DiagnosticCode::UnknownFrontmatterField,
                    format!("unknown field `{unknown}` in frontmatter `mdlit` configuration"),
                    path,
                    span,
                ));
            }
        }
    }

    builder.build()
}

/// Fallback when `frontmatter` feature is not enabled: frontmatter is ignored.
#[cfg(not(feature = "frontmatter"))]
pub fn parse_frontmatter(
    _path: &str,
    _yaml_text: &str,
    _span: Span,
    _warnings: &mut Vec<Diagnostic>,
) -> MdlitConfig {
    MdlitConfig::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_frontmatter_with_all_options() {
        let yaml = r#"
title: Demo Document
author: Test Author
mdlit:
  output: dist/bundle.py
  language: python
  deny_warnings: true
  diagnostic_spans: false
  extensions:
    custom_dsl: .dsl
    lua: lua
"#;
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
            assert_eq!(config.output(), Some("dist/bundle.py"));
            assert_eq!(config.language(), Some("python"));
            assert_eq!(config.deny_warnings(), Some(true));
            assert_eq!(config.diagnostic_spans(), Some(false));
            assert!(!config.show_spans());
            assert_eq!(config.extension_for("custom_dsl"), Some(".dsl"));
            assert_eq!(config.extension_for("lua"), Some(".lua"));
        }
        #[cfg(not(feature = "frontmatter"))]
        {
            assert_eq!(config, MdlitConfig::default());
        }
    }

    #[test]
    fn parses_rust_build_helper_frontmatter_options() {
        let yaml =
            "mdlit:\n  rust:\n    module_name: renamed\n    visibility: pub(in crate::api)\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
            assert_eq!(config.rust_module_name(), Some("renamed"));
            assert_eq!(config.rust_visibility(), Some("pub(in crate::api)"));
        }
        #[cfg(not(feature = "frontmatter"))]
        assert_eq!(config, MdlitConfig::default());
    }

    #[cfg(feature = "frontmatter")]
    #[test]
    fn serde_uses_the_same_rust_mapping_as_frontmatter() {
        let yaml = "rust:\n  module_name: renamed\n  visibility: pub(crate)\n";
        let config: MdlitConfig = yaml_serde::from_str(yaml).unwrap();
        assert_eq!(config.rust_module_name(), Some("renamed"));
        assert_eq!(config.rust_visibility(), Some("pub(crate)"));

        let serialized = yaml_serde::to_value(&config).unwrap();
        assert_eq!(serialized["rust"]["module_name"].as_str(), Some("renamed"));
        assert_eq!(
            serialized["rust"]["visibility"].as_str(),
            Some("pub(crate)")
        );
        let default = yaml_serde::to_value(MdlitConfig::default()).unwrap();
        assert!(default.get("rust").is_none());
    }

    #[cfg(feature = "frontmatter")]
    #[test]
    fn malformed_and_unknown_rust_frontmatter_fields_warn() {
        let yaml = "mdlit:\n  rust: 3\n";
        let mut warnings = Vec::new();
        parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].message.contains("must be a mapping"));

        let yaml = "mdlit:\n  rust:\n    visibility: false\n    typo: x\n";
        warnings.clear();
        parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        assert_eq!(warnings.len(), 2);
        assert!(
            warnings
                .iter()
                .any(|warning| warning.message.contains("must be a string"))
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.code == DiagnosticCode::UnknownFrontmatterField)
        );
    }

    #[test]
    fn frontmatter_without_mdlit_is_ignored_cleanly() {
        let yaml = "title: Static Site Post\ndate: 2026-09-04\ntags: [a, b]\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        assert!(warnings.is_empty());
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn malformed_yaml_emits_warning() {
        let yaml = "title: 'unclosed single quote\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::MalformedFrontmatter);
        }
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn non_mapping_mdlit_emits_warning() {
        let yaml = "mdlit: 42\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::MalformedFrontmatter);
        }
        assert_eq!(config, MdlitConfig::default());
    }

    #[test]
    fn unknown_frontmatter_field_emits_warning() {
        let yaml = "mdlit:\n  output: foo.py\n  priority: 10\n";
        let mut warnings = Vec::new();
        let config = parse_frontmatter("test.md", yaml, Span::new(0, 0, 1, 1), &mut warnings);
        #[cfg(feature = "frontmatter")]
        {
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0].code, DiagnosticCode::UnknownFrontmatterField);
            assert_eq!(config.output(), Some("foo.py"));
        }
        #[cfg(not(feature = "frontmatter"))]
        {
            let _ = config;
        }
    }

    #[test]
    fn merge_overrides_specified_fields_and_preserves_unspecified() {
        let mut base = MdlitConfig::builder()
            .output("base.py")
            .language("python")
            .deny_warnings(false)
            .diagnostic_spans(true)
            .extension("dsl", ".dsl")
            .build();

        let override_config = MdlitConfig::builder()
            .output("override.py")
            .deny_warnings(true)
            .diagnostic_spans(false)
            .extension("custom", ".cst")
            .build();

        base.merge(override_config);

        assert_eq!(base.output(), Some("override.py"));
        assert_eq!(base.language(), Some("python"));
        assert_eq!(base.deny_warnings(), Some(true));
        assert!(base.should_deny_warnings());
        assert_eq!(base.diagnostic_spans(), Some(false));
        assert!(!base.show_spans());
        assert_eq!(base.extension_for("dsl"), Some(".dsl"));
        assert_eq!(base.extension_for("custom"), Some(".cst"));
    }

    #[test]
    fn empty_merge_does_not_alter_config() {
        let base = MdlitConfig::builder()
            .output("main.py")
            .language("python")
            .deny_warnings(false)
            .extension("py", ".py")
            .build();

        let merged = base.clone().merged(MdlitConfig::default());
        assert_eq!(base, merged);
        assert!(!merged.should_deny_warnings());
        assert!(merged.show_spans());
    }
}
