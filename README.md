# mdlit

`mdlit` keeps Markdown as source for both documentation and executable code. Ordinary
Markdown clients render the original file; named fenced blocks are materialized only
when requested.

This README documents behavior available in the current checkout. Forward-looking
syntax and workflow changes belong in [`plan.md`](plan.md); [`tasks.md`](tasks.md) tracks
implementation work between them.

## Commands

```text
mdlit check examples/basic.md
mdlit emit examples/basic.md | python
mdlit emit examples/basic.md > generated.py
mdlit emit examples/basic.md -o
mdlit emit examples/basic.md -o generated
```

`stdout` contains generated source only for single-language documents. Parse and graph
diagnostics, plus warnings, go to `stderr`. With multiple languages, `-o` writes one
file per language using canonical suffixes (e.g. `.py`, `.rs`). Emission does not
execute code or create files beside the Markdown source unless `-o` is specified.
Piping generated output to Python runs it with the caller's existing interpreter and
environment. Use `--deny-warnings` on `check` or `emit` when warnings must fail CI;
denied warnings never produce generated stdout.

## Local syntax

The first info-string token is a language. A `$name` declaration or `{ id = "name" }`
inline TOML table makes a block referenceable; `@{name}` on a complete line expands it
at that location.

````markdown
```python { id = "imports", once = true }
from operator import add
```

```python $main
@{imports}
print(add(2, 3))
```

```python { id = "main", append = true, sep = "\n\n" }
print("done")
```
````

Declarations support both compact shorthand and extended inline TOML tables:
- **Compact**: `$name`, `${name with spaces}`, `$[name]` (include-once), `$name+` (append extension), and `$[*]` (explicit root).
- **Extended TOML**: `{ id = "name", once = true, append = true, sep = "\n" }`, and `{ id = "*" }` (explicit root).

Without `$[*]`, ordinary named blocks that no named block references are implicit
output sections. A `$[*]` block is an explicit root and emits only its reachable
closure, warning about named blocks outside that closure. `$[name]` (or `once = true`)
declares an include-once block, and `$name+` / `append = true` appends source-order
extension pieces to a base declaration (with optional `sep` separator strings). `check`
validates all named blocks and references; `emit` applies include-once cardinality to
its selected output closure.

Unnamed fenced blocks remain documentation/example code and are never emitted.

The core parser and resolver retain source spans and support language-neutral graphs
and multiple language outputs.

## Document frontmatter configuration

Markdown documents can include optional YAML frontmatter delimited by `---` at the top of the file. Document-level defaults and language mappings are configured under the `mdlit:` namespace:

````markdown
---
title: My Tool
mdlit:
  output: src/main.rs
  language: rust
  deny_warnings: true
  extensions:
    my_dsl: .dsl
---
````

- `output`: Default output file or directory when running `mdlit emit` without `-o`.
- `language`: Filter emission to a specific target language.
- `deny_warnings`: Enforce strict mode (`--deny-warnings`) for `check` and `emit` on this document.
- `diagnostic_spans`: Whether to show code snippets and caret spans in diagnostics (`true` by default; set `false` for concise single-line locations).
- `extensions`: Map custom or unrecognized language tags to file extensions, suppressing `MDLIT102` fallback warnings.

Non-`mdlit` frontmatter keys (such as `title`, `author`, `tags`) are standard documentation metadata and are ignored without warnings.

## Python workflow and security

[`examples/pytest.md`](examples/pytest.md) shows ordinary pytest functions, helper
macros, an explicit `$[*]` root, and an extension piece. GitHub and VS Code display
that file as normal Markdown; they do not expand `@{...}` references or execute its
fenced blocks.

`check` and `emit` never execute generated code. Piping generated code to an interpreter
is the explicit execution boundary: it inherits that process's environment and
permissions. Running Markdown can execute arbitrary code, just like running a Python file.

The optional pytest package collects configured `test_*.md` and `*_test.md` files
only when enabled with `--mdlit` or `mdlit = true`; ordinary pytest discovery
remains unchanged otherwise. For repository development, use uv:

```text
uv sync --locked
uv run --locked maturin develop --release
uv run --locked pytest --mdlit
```

A normal package installation with `pip install .` is also supported.

Use `mdlit_patterns` in `pytest.ini` to choose different file names. The plugin
writes generated modules under pytest's cache directory; runtime tracebacks therefore
refer to generated Python files until source mapping is added.

## Python development with uv

Install and run the Python tests with uv:

```text
uv sync --locked
uv run --locked maturin develop --release
uv run --locked pytest tests/python
```

`maturin develop` places the native extension beside the editable Python package;
run it again after cleaning ignored build artifacts. `crates/mdlit-python` contains the
Rust/PyO3 extension; `python/mdlit` contains the thin
pure-Python pytest package. They are separate layers, not duplicate packages. A
complete package using the plugin through a local uv path reference is in
[`examples/python-package`](examples/python-package):

```text
cd examples/python-package
uv run --locked --reinstall-package pytest-mdlit pytest
```

Test files are grouped by purpose: `tests/fixtures/documents` contains Markdown
inputs (organized into `valid/` and `invalid/` subdirectories), `tests/fixtures/expected`
contains generated-source goldens, and `tests/python` contains installed-package
pytest integration tests.

## Comparison with other literate programming tools

The classic `wc` program from Knuth's *Literate Programming* has been adapted from
its [`noweb` source](examples/external-sources/wc.nw) into
[`examples/external-converted/wc.md`](examples/external-converted/wc.md). The table below shows how `noweb` constructs map
to `mdlit` syntax:

| noweb | mdlit | Notes |
|---|---|---|
| `<<*>>=` | `` ```c $[*] `` | Explicit root |
| `<<Name>>=` (first) | `` ```c $Name `` or `` ```c ${Name} `` | Base declaration; braces needed for names with spaces |
| `<<Name>>=` (subsequent) | `$Name+` / `${Name}+` | Append extension piece |
| `<<Name>>` in code | `@{Name}` | Reference expansion |
| `[[ident]]` | `` `ident` `` | Inline code in prose |
| `\section`, `\subsection` | `##` headings | LaTeX → Markdown structure |
| `{\tt text}`, `{\em text}` | `` `text` ``, `*text*` | LaTeX → Markdown inline formatting |
