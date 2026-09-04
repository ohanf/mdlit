# Literate Programming Harness in Rust — Execution Plan

## 1. Product definition

Build a Rust core that treats Markdown as the canonical source for prose and code.
GitHub, VS Code, and other Markdown clients render the original files directly; the
project does **not** generate woven documentation.

Execution still needs a source-materialization step: the harness parses fenced blocks,
resolves block references, and produces one or more source streams from the languages
present in the document. Call this `resolve` or `materialize`, not `weave`.

Initial deliverables:

- CommonMark/GFM-compatible fenced-code parsing.
- Named code blocks and deterministic dependency references between them.
- Compact declarations plus extended inline-TOML block metadata.
- A Rust CLI powered by `clap` that validates documents, provides diagnostic
  discovery (`--list-warnings`, `--list-diagnostics`), and emits inferred language output
  to stdout or, with `-o`, to language-suffixed files; unknown language tags warn and
  provide a language-tag suffix instead of blocking materialization.
- Clear, clippy-like diagnostics powered by `codespan-reporting` with primary and
  secondary source spans, contextual labels, terminal autodetection with Unicode box
  drawing on interactive TTYs, clean plain-text output on pipes/redirects, and a
  `--no-diagnostic-spans` configuration switch for concise single-line output.
- A diagnostic explanation command (`mdlit explain <CODE>`) providing in-depth rationale,
  erroneous examples, and remediation steps.
- A root `Justfile` for formatting, checking, testing, linting, CI, and invalid fixture
  demonstration (`show-invalid`).
- Python as the first output language; execution uses a pipe to the user's existing
  Python environment.
- A stable core API and PyO3/pytest plugin (`pytest-mdlit`) for collecting and running
  tests directly from Markdown files.

Later deliverables:

- Document-level YAML frontmatter (`---`) for configuring default output targets, language
  defaults, and document-level strictness without external configuration files.
- Optional Markdown indexes/TOCs linking code chunks and IDs.
- Optional Mermaid and DOT graph output for inspection and debugging.
- Project-scale multi-file emission (`mdlit emit --project`) and directory tree
  materialization, supported by an optional `mdlit.toml` project manifest.
- Native build-system integrations for project consumers: Cargo `build.rs` for Rust, and
  a `setuptools` / PEP 517 build extension for building and publishing Python wheels
  directly from Markdown sources.
- Dogfooding: migrate the Python bindings' Rust source to Markdown-backed native-build
  generation once that path is stable, without making a Rust language backend a separate
  product commitment.
- Literate "Spec-as-Code" methodology and agent skills, merging spec-driven
  development with executable implementations to eliminate spec rot.
- Additional language backends without changing Markdown syntax or core graph
  semantics.

### Documentation roles

The repository should separate shipped behavior from future design:

- `README.md` is the current-state user guide. It documents only behavior available in
  the checkout: supported syntax, commands, installation, examples, execution/security
  boundaries, and known limitations.
- `plan.md` is the forward-looking product and architecture document. It records the
  intended contract, unresolved decisions, milestones, and post-MVP vision; it is not a
  promise that every listed feature is already shipped.
- `tasks.md` is the bridge. It turns plan items into ordered, testable work, records
  completion status, and points back to the current README contract when behavior
  changes. Completed tasks should not be the only source of truth for users.

The repository currently has a usable Python workflow corresponding to the original
local resolver and pytest milestones. Keep that shipped baseline in `README.md`; track
inferred multi-language output, extended metadata, and the remaining contract changes as
new tasks before presenting them as current CLI behavior.

## 2. Recommended v1 language and declaration syntax

Use this syntax inside ordinary fenced Markdown blocks. The compact `$...` form is
kept for simple declarations; the inline TOML table is used when block metadata needs
to be explicit or extended:

````markdown
```python { id = "imports", once = true }
from calculator import add
```

```python { id = "tests" }
@{imports}

def test_add():
    assert add(2, 3) == 5
```

```python { id = "tests", append = true, sep = "\n\n" }
def test_subtract():
    assert add(5, -2) == 3
```

```python $[*]
@{tests}
```
````

`$[*]` is optional. Without it, ordinary named blocks that are not referenced by
another block are implicit output sections for their language. A root with no language
(`$[*]` as the only declaration token) is a deliberate mixed-language aggregate; its
authors are responsible for making the resulting stream render or execute correctly.

### Block declarations

- A language label is the first info-string token when present. Normal named blocks
  require a language. The only language-less v1 declaration is the aggregate root,
  written with `$[*]` as its declaration token.
- A normal block can use the compact form `$imports`, `${complex looping logic}`,
  `$[imports]`, or a trailing `+` extension. The `$`/bracket notation is a shorthand
  for the metadata table below.
- The extended form is one inline TOML table, for example
  `{ id = "imports", once = true }`. `id` is required and is a string without the
  `$` marker. Supported v1 fields are:
  - `id`: canonical, case-sensitive block ID. The reserved value `"*"` denotes a
    root and is not referenceable.
  - `append`: boolean equivalent to a trailing `+`; it requires a matching base.
  - `once`: boolean equivalent to `$[id]`; the logical block may be emitted through
    at most one reachable reference per output operation.
  - `sep`: optional TOML string inserted between the base and each appended piece. It
    requires `append = true`; standard TOML basic-string escapes such as `\n` and
    `\t` should be supported. The default separator is empty for compatibility with
    `$id+`.
- Extensions use the same ID as their base, set `append = true`, and are concatenated
  in source order. Their language and include-once role must match the base. A plain
  duplicate ID, missing extension base, root extension, invalid `sep`, or conflicting
  role is an error. Unknown TOML fields emit a warning (`MDLIT017`) and are denied when
  `--deny-warnings` is enabled.
- `$[*]` marks the optional root block; in the verbose form, `{ id = "*" }` has the
  same meaning. Allow at most one language-specific root per language and at most one
  language-neutral root; reject ambiguous combinations. The root marker is not a
  normal referenceable ID and cannot be appended.
- Store canonical IDs without `$`, brackets, or `+`; IDs are case-sensitive. Empty IDs
  and malformed TOML/declaration forms are errors.
- A fenced block without an ID remains normal documentation/example code for external
  Markdown clients; it is not emitted by the harness.
- Retain the raw info string and source spans for parsing and diagnostics. The harness
  does not serialize or render Markdown, and does not need to round-trip the input.

The parser should recognize the special forms before ordinary IDs and emit precise
errors for malformed brackets, empty IDs, missing extension bases, or conflicting
roles. Other info-string metadata is not interpreted in v1.

### Showing IDs in rendered Markdown

Standard GFM generally uses a fence's first token for highlighting and does not display
arbitrary info-string metadata. The harness must not rewrite Markdown to make IDs
visible. Evaluate a source-native convention such as an adjacent visible heading or
`<details><summary>` label, with an optional consistency check against the declaration;
HTML anchors can provide navigation but are not a visible label. If no convention works
across GitHub, VS Code, and other target renderers, document that limitation and use the
opt-in index/TOC as the portable ID view.

### Document-level YAML frontmatter

While code block declarations configure individual code pieces, whole-document
settings belong at the document root. The harness supports standard YAML frontmatter
enclosed by opening and closing `---` delimiter lines at byte offset 0:

```yaml
---
title: Authentication Module Specification
mdlit:
  output: src/auth.py       # Default output path when invoked without -o
  language: python          # Default fallback language for ambiguous roots
  deny_warnings: true       # Treat warnings as hard errors for this document
---
```

Key design principles:
- **Zero tooling friction**: Standard Markdown and SSG tools (Pandoc, Jekyll, MkDocs,
  VitePress, Astro, Quarto) already support YAML frontmatter natively.
- **Namespacing**: `mdlit` configuration is nested under an `mdlit:` mapping key,
  preventing collisions with author metadata (`title`, `description`, `date`).
- **Eliminates separate configuration files**: For single-file and small multi-file
  projects, specifying `mdlit.output` in frontmatter enables zero-argument `mdlit emit`
  without requiring a dedicated `mdlit.toml` project manifest.
- **Precedence**: Frontmatter is optional. CLI arguments (`-o`, `--deny-warnings`)
  override frontmatter settings.

### References

Recommended canonical reference syntax is a complete line inside a named block:

````markdown
```python $test_add
@{imports}

def test_add():
    ...
```
````

Rules for v1:

- `@{id}` references the logical block whose declaration is compact `$id`/`$[id]`
  or whose TOML metadata has `id = "id"`.
- A reference is recognized only on a line containing optional indentation,
  `@{...}`, and optional trailing whitespace.
- References resolve within the same Markdown document.
- After language aliases are canonicalized, a reference must target a block with the
  same language as its containing block.
- Ordinary macros recursively expand at every reference. The reference line is
  replaced by the referenced body, with the reference indentation applied to each
  expanded non-empty line.
- An include-once macro declared as `$[id]` or `once = true` may have at most one reachable reference
  during one output operation. A second reference is a hard error, reported with the
  original and duplicate reference locations; it must never be silently skipped.
  “Once” means one emitted expansion, not merely one resolver-cache entry. The first
  reference determines placement and indentation, so v1 should recommend once macros
  for top-level code.
- Extensions are aggregated before expansion, so every `@{trunc}` sees the base and
  all `$trunc+`/`append = true` pieces as one macro, with their separators applied.
- Missing IDs, malformed references, and cycles are errors. A once marker does not
  break cycle detection.

Using braces for every reference avoids collision with valid Python decorator lines
such as `@pytest.fixture`. A compact `@id` form can be considered later, but must not
be added until its collision and escaping rules are defined. The same reference syntax
will work for Rust and other languages because it is line-oriented.

### Possible future cross-file references

Reserve this shape for a later project-level resolver:

```text
#{file-name}@{foreign-id}
```

It would recursively expand `foreign-id` from another Markdown file. Before
implementing it, define whether `file-name` is a relative path or logical name, how
spaces and special characters are quoted, how paths are sandboxed, how language and
include-once reference counts work across files, and how cross-file cycles are diagnosed. It
should remain a full-line directive and participate in the same dependency graph as
local references.

### Roots, language inference, and complete-file emission

The CLI has no explicit language flag. The core parses all declarations, canonicalizes
language aliases, and plans one output stream per language represented by named/root
blocks. Unnamed fences do not contribute a language or an output stream.

For each language-specific output:

1. If `$[*]` exists, emit its recursively expanded body and everything reachable from
   it through same-language references. Named blocks outside that closure are unused:
   warn and skip them.
2. If `$[*]` does not exist, treat ordinary named blocks that are not referenced by
   another block as implicit output sections. Emit each section once, expanding its
   dependencies recursively. Include-once blocks are never implicit output sections;
   an unreferenced one gets an unused warning and is skipped.
3. A language with no root and no implicit section is invalid for emission, usually
   because its graph contains a cycle.

A language-neutral root (`$[*]` with no language label) is a special aggregate root. Its
language is a wildcard: references in its body may reach blocks from different
languages, and the reachable blocks are emitted as one source-ordered mixed stream
rather than split into files. Authors are responsible for ensuring that this stream is
useful to its Markdown renderer or executable consumer. The proposed v1 rule is that
it retains explicit-root closure semantics; it does not silently add every unrelated
block. Language-specific references remain same-language only, and a neutral root
cannot be combined with language-specific roots.

This gives Knuth-style explicit roots while preserving the rootless workflow. In
rootless mode, an unreferenced ordinary block is intentional output, so it should not
be called unused. In rooted mode, the same condition is a warning because the explicit
root establishes the complete program boundary. Provide a future strict-warnings mode
for CI.

Build the reference graph and perform a stable topological sort for cycle detection,
dependency validation, and ordering of independent output sections. Recursive macro
expansion determines exact placement at each `@{id}` line; a single global topological
concatenation would destroy inline macro semantics. Source order breaks ties wherever
multiple sections or dependencies are eligible.

Output destination is determined after all streams are planned:

- One language with no `-o`: emit that stream to stdout.
- `-o` optionally takes an output basename. With no value, use the Markdown file stem;
  with a value, use that basename. Append a small canonical suffix map, initially
  `python -> .py`; additional mappings can be registered as real consumers require.
- Multiple languages without `-o` is an error, with no partial stdout. Multiple
  languages with `-o` writes one file per language using the same basename and unique
  suffix. A neutral aggregate has no language suffix and uses the basename as-is.
- A language without a registered backend or suffix emits a warning but still
  materializes. With `-o`, use a safe filename suffix derived from its canonical
  language tag (for example, `.lua`); reject unsafe path separators and
  disambiguate suffix collisions deterministically rather than creating ambiguous files.
  Execution may still reject a
  language for which no runner exists.
- All parsing, graph validation, and expansion must finish before stdout or any output
  file is written; multi-file writes should use temporary files and cleanup/rename
  behavior to avoid partial results.

Examples:

```text
mdlit check docs/example.md
mdlit emit docs/example.md | python
mdlit emit docs/example.md -o
mdlit emit docs/example.md -o generated       # generated.py for a Python document
mdlit emit docs/mixed.md                     # error: multiple output languages
mdlit emit docs/mixed.md -o generated        # generated.py and generated.lua
```

A convenient file-only invocation may be an alias for Python emission, so
`cargo run -- path/to/md | python` works for a single-language document. Diagnostics go
to stderr so invalid input cannot produce a misleading partial program on stdout.

## 3. Gaps to resolve before implementation

These are product decisions, not parser details. The recommendations below keep v1
small and predictable.

| Gap | Recommended v1 decision |
|---|---|
| Does `@` link to a block or expand its source? | Recursive macro expansion at the reference line. |
| Reference scope | Same file only in v1. Add project-wide references only after the local graph is stable. |
| Root declaration | Optional `$[*]`; at most one language-specific root per language and one language-neutral aggregate root. Reject ambiguous combinations. |
| Language-neutral root | Treat language as a wildcard, allow its reachable closure to span languages, and emit one source-ordered mixed stream. Keep explicit closure semantics; authors own syntax/rendering correctness. |
| No-root behavior | Unreferenced ordinary blocks are implicit output sections per language; include-once macros are not. |
| Explicit-root behavior | Emit only the root's reachable closure; warn and skip unreachable named blocks. |
| Duplicate IDs | Error for plain duplicate bases. Compact trailing `+` or verbose `append = true` may extend one matching base. |
| Block metadata | Accept compact `$id`/`$[id]`/`+` shorthand and strict inline TOML tables with required string `id`; support `append`, `once`, and `sep`. |
| Macro extensions | Aggregate one base plus append pieces in source order before graph resolution; apply each piece's `sep` between logical pieces. |
| Include-once macros | `$[id]` or `once = true` allows one reachable reference per output operation; multiple references are hard errors. Recommend top-level use because first-use indentation wins. |
| Separator escapes | Use standard TOML string parsing for `sep`, including escapes such as `\n` and `\t`; do not add a second escape language. |
| Unnamed fenced code | Documentation/example code only; never emitted automatically. |
| Output order | Stable topological graph validation plus source-order tie-breaking; recursive expansion controls inline placement. |
| Language selection | Infer languages from named/root declarations; provide no CLI language flag. Canonicalize aliases before graph and suffix handling. |
| Output destinations | One language/no `-o` goes to stdout. Multiple languages require `-o`; one `-o` basename produces one suffixed file per language. |
| Output suffixes | Start with a small explicit map such as `python -> .py`; unknown tags warn and use a safe language-tag suffix, disambiguating collisions rather than blocking materialization. |
| Test selection | Collect a configured/test-named Markdown file as one generated Python module from its Python root or implicit output sections. |
| Python test shape | Blocks contain normal pytest code, usually `def test_*` functions and fixtures. Direct top-level assertions are not a separate test-item model in v1. |
| Cross-language references | Reject them in language-specific blocks. Permit them only through the language-neutral aggregate root. |
| Literal reference-like text | Define and test an escape before allowing reference-like text in executable blocks; do not silently rewrite it. |
| Cross-file references | Reserve `#{file-name}@{foreign-id}` as a possible future full-line macro syntax. Define path, quoting, language, and cycle rules before implementing it. |
| Info-string attributes | Preserve raw info and spans; parse only the language, root marker, compact declaration, or supported inline TOML metadata. Unknown TOML fields warn and fail under `--deny-warnings`. |
| Rendered block IDs | Keep standard GFM rendering unmodified. Evaluate a source-native visible label/heading convention and document the limitation that arbitrary fence metadata is not automatically displayed by all Markdown clients. |
| Index/TOC output | Later opt-in CLI output should list IDs, languages, and source locations with links back to the Markdown source; it must never rewrite the canonical document. |
| Graph output | Later opt-in Mermaid or DOT output should use the validated reference graph for inspection/debugging, with stable node IDs and source locations. |
| Markdown containers | Support fenced blocks in normal GFM containers only after parser fixtures establish correct source lines; otherwise report unsupported cases explicitly. |
| Execution security | No sandbox in v1. Make execution explicit, inherit environment deliberately, and document that Markdown is executable code. |
| Python dependencies | Use the active interpreter/environment; dependency management is not part of the harness. |
| Diagnostic verbosity | Render clippy-like source excerpts via `codespan-reporting` with primary carets and secondary labels; use colored Unicode box drawing on interactive TTYs with autodetection, plain text on pipes/redirects, and a `--no-diagnostic-spans` override for concise single-line output. |
| Diagnostic explanation | Provide `mdlit explain <CODE>` to output in-depth documentation, erroneous examples, and resolution steps for any diagnostic code. |
| Document configuration | Support optional `---` YAML frontmatter for document-level settings (`mdlit.output`, `mdlit.language`, `mdlit.deny_warnings`) before requiring external project manifests. |
| Project-scale emission | Support directory tree emission (`mdlit emit --project`) to materialize complete multi-document packages, configured via frontmatter or an optional `mdlit.toml`. |
| Python wheel packaging | Provide a `setuptools` / PEP 517 build extension allowing direct publication of Python wheels on PyPI from literate Markdown without checked-in `.py` files. |
| Development methodology | Adopt a Literate "Spec-as-Code" methodology where formal specifications serve as tested implementations, supported by dedicated agent skills. |
| Failure locations | Give parse and graph errors precise Markdown locations and rich source spans. Defer traceback-to-Markdown mapping; retain enough source spans to add it later. |

The output boundary is explicit when `$[*]` is present and inferred when it is not.
This permits recursive macro expansion without also emitting every dependency block as
a standalone copy. Include-once macros make shared imports/definitions explicit and
prevent accidental duplicate expansion, while ordinary macros retain normal repeatable
expansion semantics.

The terms “weaving” and “tangling” should be avoided in user-facing commands. The
implementation parses, resolves, and expands source blocks, then emits generated code;
it does not generate or serialize documentation.

## 4. Core architecture

Proposed workspace layout:

```text
Justfile            Common format/check/test/lint/CI recipes
crates/
  mdlit-core/     Markdown model, info strings, block graph, resolver, diagnostics
  mdlit-cli/      check/emit commands
  mdlit-python/   PyO3 module exposing the stable core operations
python/
  mdlit/          Thin Python pytest hook layer using the PyO3 module
examples/         Small Markdown documents exercising the contract
tests/            parser, resolver, CLI, and integration fixtures
```

Keep the core language-neutral, but do not build a large plugin framework before a
second language exists. The useful initial boundary is:

1. **Markdown front end** — parse fenced blocks while retaining source spans,
   language labels, IDs, body text, and document order. Parse compact declarations and
   strict inline TOML metadata without changing Markdown or serializing it.
2. **Block graph** — index named blocks, validate IDs/roles, and preserve language and
   source-order information for output planning and inspection artifacts.
3. **Reference resolver** — aggregate extension pieces and separators, build dependency
   edges, discover language-specific/neutral explicit roots and implicit output sections,
   recursively expand macros, enforce include-once reference cardinality, perform stable
   graph validation/topological ordering, and report cycles.
4. **Backend/output planner** — accept resolved streams, infer output languages, map
   known languages to suffixes, derive safe fallback suffixes with warnings, and represent
   a neutral mixed stream without forcing it into a language-specific backend. Python is
   the only execution backend initially; materialization itself remains language-neutral.
5. **CLI and bindings** — expose the same parse/resolve behavior without duplicating
   it in Python. Keep index/TOC and Mermaid/DOT serializers as thin optional consumers
   of the core model.

The core must not execute arbitrary code. It should return materialized source and
structured diagnostics. Retain block/source spans for future generated-line maps, but
do not make traceback remapping part of the v1 contract. The CLI or integration layer
owns process execution.

### Diagnostics

Diagnostics aim for clippy-like clarity while remaining readable across environments.
The diagnostic engine is built with `codespan-reporting`, providing:

- Unicode box-drawing characters (`┌─`, `│`, `·`, `╭─`, `╰─`) and colored carets on
  interactive TTY terminals, autodetected via `std::io::stderr().is_terminal()`.
- Clean ANSI-free plain text when stderr is redirected, piped to a file, or when
  `NO_COLOR=1` is set in the environment.
- Contextual primary labels at the caret site (e.g. `^^^^^^ ID re-declared here`,
  `^^^^^^ referenced again here`, `^^^^^^ duplicate root declared here`).
- Contextual secondary labels for related declaration or reference sites (e.g.
  `------ block declared as include-once here`, `------ the first reachable reference is here`).
- Distant context folding (`·`) when related sections or duplicate declarations are
  separated by large spans of intervening prose.
- A boolean `diagnostic_spans` configuration setting and a CLI `--no-diagnostic-spans`
  override; when disabled, the CLI emits concise single-line diagnostics
  (`{path}:{line}:{column}: {severity}[{code}]: {message}`) without excerpts or notes.
- Diagnostic discovery through top-level `--list-warnings` and `--list-diagnostics`
  flags, and in-depth remediation guidance through `mdlit explain <CODE>`.

Every diagnostic includes, where available:

- Markdown path and a primary source span.
- One-based source line and column, with source excerpts and caret spans.
- Stable error/warning code and kind: malformed declaration, duplicate ID, missing
  reference, cycle, language mismatch, unsupported backend, output conflict, or
  execution failure. Unknown language suffixes are warnings, not materialization
  errors.
- A concise message, plus labeled secondary spans for related declarations or
  references. Include the full reference chain for recursive resolution errors.
- For duplicate include-once references, the block declaration, first reachable
  reference, and duplicate reference locations; for extensions, both piece and base
  locations.
- Generated-source locations only when a later source-map-aware backend provides them.

Retain byte offsets internally, calculate clear user-facing line/column spans, and use
stable diagnostic codes so CLI and pytest tests do not depend on fragile wording.

## 5. CLI scope

### `check`

Parse the document and validate every named block and every reference, without running
code. It should detect duplicate IDs, missing targets, cycles, malformed syntax,
invalid same-language references, ambiguous roots, and multiple reachable references
to an include-once macro. It validates every language in the document; it does not
require `--language` because that flag does not exist. `check` and `emit` accept the
`--no-diagnostic-spans` override, and the same setting may come from configuration.

### `emit`

Infer the language-specific output streams or the language-neutral aggregate stream,
recursively expand macros, validate include-once reference cardinality, and emit only
after the complete document has parsed and graph validation has succeeded.

Destination behavior:

- With one language and no `-o`, write the generated stream to stdout.
- `-o` may be supplied without a value, in which case the Markdown file stem is the
  basename, or with an explicit basename. Append the canonical language suffix.
- With multiple languages, no `-o` is an error. With `-o`, write one file per language
  using the same basename and distinct suffixes, such as `generated.py` and
  `generated.lua`.
- A language-neutral aggregate uses the basename without a language suffix because no
  single suffix is correct.

The CLI must buffer or stage all generated streams before writing stdout or files.
Parse/graph diagnostics go to stderr and return a non-zero status, so a pipeline never
receives a misleading partial program. Multi-file output should be staged and renamed
only after all streams resolve successfully. `emit` does not generate or consume a
Markdown rendering, and v1 does not promise traceback-to-Markdown mapping.

Examples:

```text
mdlit emit docs/example.md | python
mdlit emit docs/example.md -o
mdlit emit docs/example.md -o generated
mdlit emit docs/mixed.md                     # error: multiple output languages
mdlit emit docs/mixed.md -o generated        # generated.py and generated.lua
```

A Python-first shorthand may make `mdlit docs/example.md` equivalent to `emit` for a
single-language document. Do not add project-wide discovery, dependency installation,
caching, or watch mode to this first CLI slice.

### Command-line parsing and `clap` adoption

The CLI adopts the `clap` crate (using its `derive` API) for command-line management.
This formalizes subcommands, argument validation, and flag handling while keeping
`mdlit-cli` isolated from `mdlit-core`.

Key design choices:
- Subcommands: `check`, `emit`, `explain`, and upcoming `index`/`graph`.
- Options: `-o` (optional value), `--deny-warnings`, `--no-diagnostic-spans`.
- Multi-tier help: concise quick-reference usage on `-h`, and comprehensive documentation
  with examples and pipe patterns on `--help`.
- Self-documentation: top-level `--list-warnings` and `--list-diagnostics` flags that
  enumerate all diagnostic codes (`MDLIT001` through `MDLIT017`), their default severities,
  whether they are denied under `--deny-warnings`, and concise human-readable descriptions,
  exiting with status 0.

### `explain`

Provide `mdlit explain <CODE>` (e.g. `mdlit explain MDLIT003`) to print in-depth
documentation for any error or warning code:
- Rule summary and default severity.
- Architectural rationale explaining why the rule is enforced.
- An example of invalid Markdown triggering the diagnostic.
- Remediation guidance showing how to resolve the issue (e.g. using `+` to append vs.
  choosing a unique ID).

### Project-scale emission (`--project`)

Materialize an entire directory tree of literate documents:
- `mdlit emit --project docs/ -o src/` discovers all Markdown documents in a tree,
  validates them, and writes the generated output tree.
- Output destinations can be defined in document-level YAML frontmatter (`mdlit.output`)
  or configured centrally via an optional `mdlit.toml` project manifest.
- Staging and atomic writes ensure that if any file in the project fails validation,
  no partial source files are written.

### Later inspection output

Add opt-in CLI flags after the resolver is stable, for example `--index <FILE>` and
`--graph <FILE> --graph-format mermaid|dot`. These outputs are separate artifacts and
never rewrite Markdown:

- The index/TOC is a noweb-like Markdown document listing every logical block ID,
  language, role, and source location, with links back to the original Markdown where
  the host supports source-line anchors.
- Mermaid or DOT output visualizes reference edges, extension aggregation, roots, and
  reachability. Stable node IDs and source spans make it useful for debugging.

The exact command placement and link convention belong in Phase 0. Invalid documents
should still report diagnostics; graph generation may be offered as a debugging mode
that renders the partial parsed graph only if this behavior is explicitly documented.

### Execution boundary

The target CLI has no general `run` command. `emit` materializes source to stdout or
files; callers can pipe a single stream to an interpreter, and language-specific test
or build integrations own process execution. The current checkout may retain `run` as a
compatibility command, but the next contract removes it rather than expanding its
language-specific options.

## 6. Pytest integration

The plugin should be a thin Python-facing adapter, not a second parser.
PyO3 exposes parsing, inferred output planning, and complete-file emission; Python code
implements pytest hooks and follows pytest's collection/execution conventions.

Recommended initial contract:

- Pytest considers `.md` files according to an explicit plugin option/configuration,
  preferably matching normal test-file patterns such as `test_*.md` or `*_test.md`.
- One Markdown test file must resolve to one Python output stream, generated from its
  `$[*]` root or implicit Python output sections, with recursive macro expansion and
  include-once validation. A mixed-language aggregate is not a pytest module by default.
- Block IDs identify macros/sections, not pytest roots. Normal pytest discovery of
  `test_*` functions, fixtures, imports, and assertions determines test items.
- Reference directives are expanded or removed before pytest sees the generated module.
- Collection parses and emits only after graph validation; it does not execute arbitrary
  blocks early.
- v1 may report generated-file locations for runtime failures. Parse and graph errors
  must report Markdown locations; traceback remapping can follow later.
- A short spike must choose temporary generated files versus a custom collector while
  preserving normal pytest discovery and useful module names.

This whole-file model directly benefits from topological ordering: pytest receives one
ordinary Python module instead of a separate execution model for each block.

Package and compatibility work:

- Provide a Python package containing the pytest shim and compiled PyO3 extension.
- Test installation in a clean virtual environment, not only from the repository.
- Pin and test a supported Python/pytest version range.
- Keep plugin registration explicit during early development.

## 7. Native build-system integration and dogfooding

Do this only after the resolver and Python workflow are stable. Keep build integration
separate from language-specific graph semantics and add a language adapter only when a
real consumer needs one.

1. Define a small build-consumer API that requests resolved streams and receives source,
   diagnostics, source spans, and dependency inputs.
2. Choose one native build integration for this Rust project, likely a helper invoked
   from `build.rs` that watches Markdown inputs and writes materialized sources under
   `OUT_DIR`.
3. Add end-to-end build tests for generated modules, rerun behavior, output conflicts,
   and useful compiler/runtime locations. Do not make a dedicated Rust output backend a
   prerequisite for the core product; any required compiled-language adapter belongs to
   this consumer integration.
4. Once this path is reliable, migrate the Rust portion of the PyO3 Python bindings to
   Markdown-backed generation through the same build facility. Keep the bootstrap
   boundary explicit so building the core does not depend on the generated bindings.
5. Consider a project-specific subcommand only if the native build integration proves
   insufficient.

Do not commit generated source to the Markdown project by default. A build script must
emit rerun directives for every Markdown input and relevant configuration.

## 8. Packaging, workspace metadata, and release distribution

To prepare the crates and Python wheel for public release, build metadata and publishing
workflows must be consolidated.

### Workspace metadata unification

The root `Cargo.toml` manages shared metadata across the repository:
- `[workspace.package]` defines canonical `version`, `edition`, `license`, `authors`,
  `repository`, `homepage`, and `readme`.
- Member crates (`mdlit-core`, `mdlit-cli`) inherit fields via `<field>.workspace = true`.
- Inter-crate dependencies must explicitly declare versions alongside relative paths (e.g.
  `mdlit-core = { version = "0.1.0", path = "../mdlit-core" }`) to satisfy crates.io
  publishing requirements.
- The internal PyO3 bridge crate (`crates/mdlit-python`) is marked `publish = false` to
  prevent inadvertent standalone publishing to crates.io.

### Registry publishing pipeline

1. **crates.io:**
   - Dry-run verification: `cargo publish --dry-run -p mdlit-core` and `cargo publish --dry-run -p mdlit-cli`.
   - Sequential release: `mdlit-core` is published first to crates.io; once indexed,
     `mdlit-cli` is published.
   - Public documentation on `docs.rs` is generated automatically from `mdlit-core`
     crate-level documentation.

2. **PyPI (`pytest-mdlit`):**
   - Built and distributed as binary wheels via `maturin` and `maturin-action` in GitHub Actions.
   - Target matrix covers:
     - Linux x86_64 and aarch64 (`manylinux_2_28` / `musllinux`).
     - macOS x86_64 and arm64.
     - Windows x86_64.
     - Source distribution (`sdist` tarball).
   - Publishing uses PyPI's OpenID Connect (OIDC) Trusted Publishing for automated,
     tokenless releases triggered by release tags.

## 9. Execution phases

### Phase 0 — Freeze the small language contract

- Write fixture documents for compact declarations, inline TOML metadata, braced IDs,
  `append`, `once`, escaped `sep` values, `$[*]` roots, language-neutral roots,
  recursive references, repeated references, cycles, missing IDs, duplicate IDs, mixed
  languages, extensions, and ordinary code fences.
- Freeze the language-less-root rule: wildcard reachable closure versus automatic
  source-order collection of every named block, cross-language references from that
  root, root coexistence, and neutral-stream file naming.
- Freeze language alias canonicalization, the initial suffix map, safe language-tag
  fallback suffixes, `-o` optional-value parsing, default Markdown stem behavior,
  multiple-language errors, output conflict handling, warning/strict-warning policy, and
  CLI exit codes.
- Decide the literal-reference escape and exact handling of nested Markdown containers.
- Define the ASCII diagnostic layout, stable codes, primary/secondary labels, the
  default-on `diagnostic_spans` setting, its `--no-diagnostic-spans` override, and
  expected snapshots for parse, graph, and output-planning errors.
- Choose a source-native convention for visibly labeling IDs in rendered Markdown, or
  document the standard-GFM limitation without adding a post-processing step.
- Freeze index/TOC and graph flag placement, output formats, source-link conventions,
  and whether graph debug output can be produced from an invalid partial graph.
- Record the test-file collection convention and stdout/generated-module strategy.

**Exit condition:** fixtures and expected rooted/rootless, multi-language, and
metadata-aware output are agreed before parser code is written.

### Phase 1 — Markdown parser and intermediate representation

- Initialize the Cargo workspace.
- Use `pulldown-cmark` (Rust module `pulldown_cmark`) as the Markdown front end.
- Configure `Parser::new_ext` with the required CommonMark/GFM options and use
  `into_offset_iter()` to retain source byte ranges.
- Parse fenced blocks with backtick and tilde fences, source spans, optional language,
  info string, body, and document order.
- Parse compact declarations, the reserved `$[*]` root, and strict inline TOML metadata
  (`id`, `append`, `once`, `sep`), including standard string escapes.
- Build diagnostic rendering with clear ASCII source spans and primary/secondary labels.
- Add parser golden tests, including fences in Markdown containers if supported.

**Exit condition:** valid documents produce an accurate intermediate representation
with source spans, and malformed harness metadata fails with actionable diagnostics. No
Markdown serializer or round-trip behavior is required.

### Phase 2 — Graph resolution and macro emission

- Aggregate base blocks and `append`/`+` extension pieces in source order and apply
  each extension's separator.
- Index logical IDs and reject duplicate bases, missing extension bases, and role or
  language conflicts.
- Parse full-line `@{id}` references.
- Build the per-language and neutral-root dependency graph, detect cycles, discover
  explicit/implicit output sections, and perform stable graph validation/topological
  ordering.
- Implement recursive expansion, indentation handling, and per-output include-once
  reference counting; report duplicate reachable uses with both source locations.
- Produce an output plan that infers streams, selects known or language-tag fallback
  suffixes with warnings, and handles single stdout versus multi-file `-o` output.
- Preserve source spans for parse/graph/output-plan diagnostics; defer generated-line
  traceback maps.
- Add rooted, rootless, neutral-root, root-conflict, rootless multi-language,
  repeated-reference, extension/separator, once-macro, unused-block, output-naming,
  and negative fixtures.

**Exit condition:** `check` validates a complete document and `emit` produces the
fixture-approved rooted, rootless, or aggregate output without modifying the input file
or writing output after a failed validation.

### Phase 3 — Inferred-output CLI

- Add Python language aliases and the initial language-to-suffix map.
- Implement `check` and `emit` without a language flag. Infer one or more output
  streams, warn for unknown language backends/suffixes while still emitting their raw
  streams, and implement `-o` optional-basename behavior.
- Buffer or stage generated output until parsing, graph validation, and all output-plan
  checks succeed.
- Verify one-language stdout, one-language `-o`, multiple-language `-o`, multiple-
  language-without-`-o` failure, and neutral aggregate output.
- Test output naming, conflicts, parse/graph failures, stable output, mixed-language
  documents, and unsupported backends.

**Exit condition:** a clean checkout can emit the documented Python example and run it
with `mdlit ... | python` without a language flag or selecting a root.

### Phase 4 — Documentation and workflow validation

- Document compact and inline-TOML declarations, the distinction between render-only
  and executable blocks, separators, roots, and inferred language output.
- Add examples that render correctly on GitHub and in VS Code without preprocessing.
- Test source-native options for visibly labeling block IDs in rendered Markdown; do
  not add a required post-processing step or claim unsupported GFM behavior.
- Implement and document opt-in index/TOC output with source links, then add Mermaid
  and DOT graph output as inspection/debugging features.
- Document the security model, output naming, environment behavior, IDs, dependency
  ordering, and limitations.
- Test that emission does not change Markdown or create repository artifacts unless an
  explicit output path is requested; inspection artifacts must also be explicitly
  requested.

**Exit condition:** a new user can read the Markdown on GitHub and emit its Python
examples locally using the documented pipe command, while optional indexes and graphs
remain separate artifacts.

### Phase 5 — PyO3 and pytest plugin

- Expose the smallest stable core API needed by the plugin, including inferred output
  planning and structured diagnostics.
- Build the Python package and thin pytest hooks.
- Implement opt-in `.md` collection and whole-file Python emission.
- Preserve pytest fixtures/discovery through generated-module or custom-collector
  integration; reject ambiguous mixed-language streams by default.
- Add integration tests for collection, multiple Markdown modules, dependency order,
  failures, parse/graph locations, and plugin-disabled behavior.

**Exit condition:** `pytest` can collect and run a documented Markdown test file in a
clean environment; runtime locations may initially refer to generated files.

### Phase 6 — Native build integration

- Define and implement the selected build-consumer adapter without changing the core
  reference model or requiring a dedicated Rust language backend.
- Add the native build integration and rerun behavior, likely through `build.rs` and
  `OUT_DIR` for this repository.
- Add end-to-end build tests and document generated-source debugging and compiler/runtime
  location limits.

**Exit condition:** a native build consumer can use Markdown materialization without a
manual generation step or checked-in generated files.

### Phase 7 — Dogfood the native build path

- Move the Rust source for the PyO3 Python bindings into Markdown blocks.
- Use the stable materialization and native-build integration to generate those bindings
  during the build, rather than maintaining a parallel hand-written generated source.
- Keep core/bootstrap sources outside this generated path so the build remains
  bootstrappable and failures identify the Markdown source locations.
- Run the Python package and pytest integration tests against the dogfooded bindings.

**Exit condition:** the Python bindings are a real consumer of the Markdown-backed native
build path, with no checked-in generated binding source required.

## 10. Acceptance criteria

The MVP is complete when:

- Original Markdown remains the documentation consumed by ordinary GFM tools.
- A named block has an unambiguous language and either compact or inline-TOML metadata
  with a canonical ID.
- An optional `$[*]` root emits its reachable macro closure; without a root, implicit
  output sections produce complete per-language streams. A language-neutral root can
  intentionally produce one mixed stream.
- Recursive references expand correctly, duplicate reachable references to include-once
  macros fail hard, and append extensions concatenate with their configured separators
  in source order.
- Missing, duplicate, malformed, cross-language, ambiguous-root, and cyclic references
  fail before code is written, with clear ASCII Markdown source spans.
- Unnamed code blocks are not emitted accidentally; rooted unreachable blocks warn and
  are skipped.
- The CLI has no language flag: one language emits to stdout by default, while `-o`
  writes one appropriately suffixed file or one file per inferred language. Unknown
  language tags warn and use a safe tag-derived suffix while still emitting.
- Python code can be checked, emitted, piped to Python, and saved with a redirect; no
  general execution command is required.
- Generated artifacts are explicit stdout/output-path results, never implicit repository
  output. Index and graph artifacts are also opt-in and separate from the source.
- Core tests cover parser, metadata, graph ordering, output planning, CLI failures, and
  execution-boundary documentation. Traceback mapping is a later enhancement.

Pytest and Cargo support are post-MVP milestones, not prerequisites for proving the
Markdown/block model.

## 11. Main risks

- **Reference syntax collision:** Python decorators are the clearest reason to keep
  braced, full-line references in v1.
- **Metadata grammar:** inline TOML must coexist with Markdown info strings and compact
  syntax; strict parsing, escape handling, and unknown-field diagnostics need fixtures.
- **Macro/output ambiguity:** explicit roots, implicit sections, recursive expansion,
  neutral mixed roots, and include-once behavior need precise fixtures. Do not silently
  infer a global exactly-once policy for ordinary macros.
- **Language/output ambiguity:** inferred languages, unsupported backends, fallback
  suffixes, optional `-o` values, warnings, and multi-file writes need deterministic
  behavior before any output is produced.
- **Extension semantics:** aggregate append pieces before graph resolution so references,
  cycle checks, separators, and warnings operate on logical blocks rather than physical
  fences.
- **Diagnostic quality:** byte offsets, Unicode/tabs, related spans, readable ASCII
  rendering, and the concise-output switch must agree; snapshot representative failures
  and warnings.
- **Rendered ID visibility:** standard GFM does not promise to display arbitrary fence
  metadata, so any visible-ID convention must remain source-native and not require a
  rewriting pass.
- **Index/graph links:** generated inspection artifacts can become stale or host-specific;
  retain source spans and document link/format limitations.
- **Test-module behavior:** freeze how Markdown filenames opt into pytest collection and
  how generated modules are named before plugin implementation.
- **Source-map quality:** stdout pipes and generated files defer traceback mapping; keep
  source spans and add mappings only after the emission contract is stable.
- **Markdown edge cases:** parser behavior can diverge from GitHub rendering; use
  pulldown-cmark's event offsets and fixture behavior that matters to the project.
- **Execution safety:** parsing Markdown is safe, running it is not. Require explicit
  commands and document inherited environment/process permissions.
- **Dogfood bootstrap:** generated PyO3 bindings must not be needed to build the core
  that materializes them; keep the build order and fallback path explicit.
- **Premature genericity:** keep language-independent graph logic, but implement only
  Python execution until a second backend exposes real common requirements.

## 12. Literate Spec-as-Code methodology and agent ecosystem

### The "Spec-as-Code" methodology

Spec-Driven Development (SDD) is a proven engineering practice where specifications,
invariants, and design rationale are authored before implementation. However, traditional
SDD suffers from chronic "spec rot": as codebases evolve, separate design documents and
PRDs rapidly drift out of date and lose authority.

`mdlit` bridges this gap through a **Literate Spec-as-Code** workflow:
1. **The specification is the implementation**: The Markdown document is simultaneously
   the architectural specification, API design, mathematical exposition, and executable code.
2. **Invariants are verifiable**: Test blocks embedded directly within the literate
   specification (executed via `pytest-mdlit`) test behavioral claims in place.
3. **CI enforces synchronization**: Changes to implementation or spec must pass `mdlit check`
   and the test suite simultaneously. A broken spec breaks the build.
4. **Human and agent readability**: Humans read the prose narrative and reasoning; agents
   navigate the dependency graph, understand design constraints, and edit the specification
   in context.

### Agent skills and guidance

To make `mdlit` a first-class tool for autonomous and pair-programming AI agents:
- **Skill definition (`skills/mdlit/SKILL.md`)**: Teaches agents the complete grammar
  (`$id`, `$[root]`, `+`, `sep`, `@{id}`, inline TOML), execution boundaries, and
  diagnostic remediation patterns.
- **Spec-as-Code agent workflow**: Instructs agents to approach feature requests and bug
  fixes by updating the literate specification document, validating syntax with
  `mdlit check`, inspecting diagnostics with `mdlit explain`, and verifying behavior with
  `pytest`.
- **Diagnostic self-healing**: Equips agents to query `mdlit explain <CODE>` upon encountering
  diagnostics to autonomously resolve graph cycles, role conflicts, and missing references.
