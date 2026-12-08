use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::diagnostics::{DiagnosticCode, LitError, Severity};
use crate::{emit_document, parse_document};

const GENERATED_MODULES_FILE: &str = "mdlit_modules.rs";

/// Error while generating Rust modules from a Markdown source tree.
#[derive(Debug)]
pub enum BuildError {
    MissingCargoEnvironment(&'static str),
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    Parse {
        path: PathBuf,
        source: LitError,
    },
    NoRustOutput {
        path: PathBuf,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCargoEnvironment(name) => write!(
                formatter,
                "register_literate_modules must run from a Cargo build script (missing {name})"
            ),
            Self::Io {
                operation,
                path,
                source,
            } => write!(
                formatter,
                "failed to {operation} `{}`: {source}",
                path.display()
            ),
            Self::Parse { path, source } => {
                write!(formatter, "failed to parse `{}`:\n{source}", path.display())
            }
            Self::NoRustOutput { path } => write!(
                formatter,
                "Markdown document `{}` has no Rust output",
                path.display()
            ),
        }
    }
}

impl Error for BuildError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Discover Markdown files and generate a Rust module tree in Cargo's `OUT_DIR`.
///
/// Paths are relative to `CARGO_MANIFEST_DIR` unless absolute. Every `.md` file must
/// contain Rust output. Module names default to directory names and file stems.
/// `mdlit.rust.module_name` overrides a document's leaf name, and
/// `mdlit.rust.visibility` overrides its visibility (`private` emits no modifier).
/// By default, document modules with effective names starting with `_` are private;
/// all other modules are public. Rust validates names, collisions, and visibility.
/// The generated file is `mdlit_modules.rs`. Add the build dependency with
/// the `build` feature:
///
/// ```toml
/// [build-dependencies]
/// mdlit-core = { version = "0.1", features = ["build"] }
/// ```
///
/// Call this from `build.rs`:
///
/// ```ignore
/// fn main() {
///     mdlit_core::register_literate_modules("src/literate")
///         .expect("failed to generate literate modules");
/// }
/// ```
///
/// Then include the generated module tree from the crate source:
///
/// ```ignore
/// pub mod literate {
///     include!(concat!(env!("OUT_DIR"), "/mdlit_modules.rs"));
/// }
/// ```
///
/// The generated modules are nested under `literate` in this example. Each document
/// is resolved independently as Rust, regardless of `mdlit.language`; references
/// cannot cross Markdown files. `mdlit.output` is ignored because this helper writes
/// modules into Cargo's `OUT_DIR`. `mdlit.deny_warnings` turns document and Rust
/// resolution warnings into build errors. `mdlit.diagnostic_spans` does not affect
/// Cargo warning formatting, which is always concise. The `frontmatter` feature
/// is enabled by default, but `build` does not enable it when default features
/// are disabled. The helper emits `cargo:rerun-if-changed` for `src_dir` and
/// reports Markdown warnings through Cargo's build-script warning channel.
pub fn register_literate_modules(src_dir: impl AsRef<Path>) -> Result<(), BuildError> {
    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .ok_or(BuildError::MissingCargoEnvironment("CARGO_MANIFEST_DIR"))?;
    let out_dir = env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or(BuildError::MissingCargoEnvironment("OUT_DIR"))?;

    let src_dir = src_dir.as_ref();
    let src_dir = if src_dir.is_absolute() {
        src_dir.to_path_buf()
    } else {
        manifest_dir.join(src_dir)
    };
    if !src_dir.is_dir() {
        return Err(BuildError::Io {
            operation: "read directory",
            path: src_dir,
            source: io::Error::new(io::ErrorKind::NotFound, "source directory does not exist"),
        });
    }

    println!("cargo:rerun-if-changed={}", src_dir.display());
    generate_literate_modules(&src_dir, &out_dir).map(|_| ())
}

#[derive(Default)]
struct ModuleNode {
    sources: Vec<(String, String)>,
    children: BTreeMap<String, ModuleNode>,
}

fn generate_literate_modules(src_dir: &Path, out_dir: &Path) -> Result<PathBuf, BuildError> {
    let mut markdown_files = Vec::new();
    collect_markdown_files(src_dir, &mut markdown_files)?;
    markdown_files.sort();

    let mut root = ModuleNode::default();
    for path in markdown_files {
        let relative = path
            .strip_prefix(src_dir)
            .expect("discovered under source root");
        let mut module_path = module_path(relative);
        let source = fs::read_to_string(&path).map_err(|source| BuildError::Io {
            operation: "read Markdown file",
            path: path.clone(),
            source,
        })?;
        let document =
            parse_document(path.to_string_lossy().into_owned(), &source).map_err(|source| {
                BuildError::Parse {
                    path: path.clone(),
                    source,
                }
            })?;
        if let Some(name) = document.config.rust_module_name() {
            *module_path.last_mut().expect("module path has a leaf") = name.to_owned();
        }
        let visibility = document
            .config
            .rust_visibility()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if module_path.last().is_some_and(|name| name.starts_with('_')) {
                    "private".to_owned()
                } else {
                    "pub".to_owned()
                }
            });
        let resolution = emit_document(&document, "rust").map_err(|source| {
            for warning in &document.warnings {
                emit_build_warning(warning.format_with_options(false));
            }
            if source
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == DiagnosticCode::NoOutput)
            {
                BuildError::NoRustOutput { path: path.clone() }
            } else {
                BuildError::Parse {
                    path: path.clone(),
                    source,
                }
            }
        })?;
        if document.config.should_deny_warnings() && !resolution.warnings.is_empty() {
            let diagnostics = resolution
                .warnings
                .into_iter()
                .map(|mut diagnostic| {
                    diagnostic.severity = Severity::Error;
                    diagnostic.message = format!("warning denied: {}", diagnostic.message);
                    diagnostic
                })
                .collect();
            return Err(BuildError::Parse {
                path: path.clone(),
                source: LitError::new(diagnostics),
            });
        }
        for warning in &resolution.warnings {
            emit_build_warning(warning.format_with_options(false));
        }

        let mut node = &mut root;
        for component in &module_path {
            node = node.children.entry(component.clone()).or_default();
        }
        node.sources.push((visibility, resolution.source));
    }

    fs::create_dir_all(out_dir).map_err(|source| BuildError::Io {
        operation: "create output directory",
        path: out_dir.to_path_buf(),
        source,
    })?;
    let generated_path = out_dir.join(GENERATED_MODULES_FILE);
    let mut generated = String::from("// Generated by mdlit-core; do not edit.\n");
    render_modules(&root, &mut generated);
    fs::write(&generated_path, generated).map_err(|source| BuildError::Io {
        operation: "write generated module file",
        path: generated_path.clone(),
        source,
    })?;
    Ok(generated_path)
}

fn emit_build_warning(message: String) {
    println!("cargo:warning={}", message.replace(['\n', '\r'], " "));
}

fn collect_markdown_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), BuildError> {
    let entries = fs::read_dir(directory).map_err(|source| BuildError::Io {
        operation: "read directory",
        path: directory.to_path_buf(),
        source,
    })?;
    let mut paths = entries
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|source| BuildError::Io {
                    operation: "read directory entry",
                    path: directory.to_path_buf(),
                    source,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();

    for path in paths {
        let metadata = fs::symlink_metadata(&path).map_err(|source| BuildError::Io {
            operation: "inspect path",
            path: path.clone(),
            source,
        })?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_markdown_files(&path, files)?;
        } else if metadata.is_file() && path.extension().is_some_and(|extension| extension == "md")
        {
            files.push(path);
        }
    }
    Ok(())
}

fn module_path(relative: &Path) -> Vec<String> {
    relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .chain(std::iter::once(
            relative
                .file_stem()
                .expect("Markdown path has a file stem")
                .to_string_lossy()
                .into_owned(),
        ))
        .collect()
}

fn render_modules(node: &ModuleNode, generated: &mut String) {
    for (name, child) in &node.children {
        use fmt::Write as _;
        let declarations = child.sources.len().max(1);
        for index in 0..declarations {
            let declaration = child.sources.get(index);
            let visibility = declaration.map_or("pub", |(visibility, _)| visibility.as_str());
            if !visibility.is_empty() && visibility != "private" {
                write!(generated, "{visibility} ").expect("writing to a String cannot fail");
            }
            writeln!(generated, "mod {name} {{").expect("writing to a String cannot fail");
            if let Some((_, source)) = declaration {
                generated.push_str(source);
                if !source.ends_with('\n') {
                    generated.push('\n');
                }
            }
            // Keep descendants in one declaration even when duplicate documents are emitted.
            if index + 1 == declarations {
                render_modules(child, generated);
            }
            generated.push_str("}\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::generate_literate_modules;

    static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("mdlit-build-test-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_document(root: &Path, relative_path: &str, source: &str) {
        let path = root.join(relative_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    #[test]
    fn generates_nested_rust_modules_from_markdown() {
        let root = temp_dir();
        let source = root.join("docs");
        let output = root.join("out");
        write_document(
            &source,
            "math/add.md",
            "```rust $[*]\npub fn add() -> i32 { 1 + 2 }\n```\n",
        );

        let generated = generate_literate_modules(&source, &output).unwrap();
        let code = fs::read_to_string(generated).unwrap();

        assert!(code.contains("pub mod math"));
        assert!(code.contains("pub mod add"));
        assert!(code.contains("pub fn add() -> i32 { 1 + 2 }"));

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(feature = "frontmatter")]
    #[test]
    fn frontmatter_overrides_leaf_name_and_visibility() {
        let root = temp_dir();
        let source = root.join("docs");
        for (file, options) in [
            (
                "parent/_original.md",
                "    module_name: chosen-name\n    visibility: pub(crate)\n",
            ),
            ("default.md", "    module_name: _renamed\n"),
            ("hidden.md", "    visibility: private\n"),
        ] {
            write_document(
                &source,
                file,
                &format!(
                    "---\nmdlit:\n  rust:\n{options}---\n```rust $[*]\npub fn f() {{}}\n```\n"
                ),
            );
        }
        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();
        assert!(code.contains("pub mod parent {\npub(crate) mod chosen-name {"));
        assert!(code.contains("\nmod _renamed {"));
        assert!(code.contains("\nmod hidden {"));
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(feature = "frontmatter")]
    #[test]
    fn duplicate_overridden_leaf_names_emit_duplicate_declarations_in_order() {
        let root = temp_dir();
        let source = root.join("docs");
        for (file, function) in [("a.md", "first"), ("b.md", "second")] {
            write_document(
                &source,
                file,
                &format!(
                    "---\nmdlit:\n  rust:\n    module_name: same\n---\n```rust $[*]\npub fn {function}() {{}}\n```\n"
                ),
            );
        }
        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();
        assert_eq!(code.matches("pub mod same {").count(), 2);
        assert!(code.find("fn first").unwrap() < code.find("fn second").unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn accepts_unicode_rust_module_identifiers() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(
            &source,
            "math/数学.md",
            "```rust $[*]\npub fn answer() -> u8 { 42 }\n```\n",
        );

        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();
        assert!(code.contains("pub mod 数学"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn underscore_markdown_names_generate_private_modules() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(
            &source,
            "api/_internal.md",
            "```rust $[*]\npub fn helper() {}\n```\n",
        );

        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();

        assert!(code.contains("pub mod api {"));
        assert!(code.contains("mod _internal {"));
        assert!(!code.contains("pub mod _internal {"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn emits_module_names_for_the_compiler_to_validate() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(
            &source,
            "not-valid.md",
            "```rust $[*]\npub fn test() {}\n```\n",
        );

        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();
        assert!(code.contains("pub mod not-valid {"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn combines_document_source_with_nested_markdown_modules() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(
            &source,
            "guide.md",
            "```rust $[*]\npub fn guide() {}\n```\n",
        );
        write_document(
            &source,
            "guide/intro.md",
            "```rust $[*]\npub fn intro() {}\n```\n",
        );

        let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
        let code = fs::read_to_string(generated).unwrap();
        assert!(code.contains("pub mod guide {"));
        assert!(code.contains("pub fn guide() {}"));
        assert!(code.contains("pub mod intro {"));
        assert!(code.contains("pub fn intro() {}"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolves_rust_independently_of_frontmatter_language_and_other_outputs() {
        let root = temp_dir();
        let source = root.join("docs");
        let body = "```rust $[*]\npub fn okay() {}\n```\n```python $[one]\nvalue = 1\n```\n```python $[*]\n@{one}\n@{one}\n```\n";
        for frontmatter in ["", "---\nmdlit:\n  language: python\n---\n"] {
            write_document(&source, "guide.md", &format!("{frontmatter}{body}"));
            let generated = generate_literate_modules(&source, &root.join("out")).unwrap();
            let code = fs::read_to_string(generated).unwrap();
            assert!(code.contains("pub fn okay() {}"));
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(feature = "frontmatter")]
    #[test]
    fn denies_document_and_rust_resolution_warnings() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(
            &source,
            "guide.md",
            "---\nmdlit:\n  deny_warnings: true\n  custom_option: yes\n---\n```rust $[*]\npub fn okay() {}\n```\n```rust $unused\nfn unused() {}\n```\n",
        );

        let error = generate_literate_modules(&source, &root.join("out")).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("warning denied:"));
        assert!(message.contains("unknown field `custom_option`"));
        assert!(message.contains("unreachable"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_markdown_without_a_rust_output() {
        let root = temp_dir();
        let source = root.join("docs");
        write_document(&source, "guide.md", "A document with no code blocks.\n");

        let error = generate_literate_modules(&source, &root.join("out")).unwrap_err();
        assert!(error.to_string().contains("no Rust output"));

        fs::remove_dir_all(root).unwrap();
    }
}
