# Literate Programming Harness in Rust — Execution Plan

## 1. Product definition

Build a Rust core that treats Markdown as the canonical source for prose and code.
GitHub, VS Code, and other Markdown clients render the original files directly; the
project does **not** generate woven documentation.

Execution still needs a source-materialization step: the harness parses fenced blocks,
resolves block references, and produces code for a selected language. Call this
`resolve` or `materialize`, not `weave`.

Initial deliverables:

- CommonMark/GFM-compatible fenced-code parsing.
- Named code blocks and deterministic dependency references between them.
- A Rust CLI that validates documents and emits complete source code to stdout.
- A root `Justfile` for formatting, checking, testing, linting, and CI commands.
- Python as the first output language; execution can use a pipe to the user's existing
  Python environment.
- A stable core API that a future PyO3/pytest integration can reuse.

Later deliverables:

- A pytest plugin that collects tests from Markdown files.
- Rust source materialization and Cargo/`build.rs` integration.
- Additional language backends without changing Markdown syntax or core graph
  semantics.

## 2. Recommended v1 language

Use this syntax inside ordinary fenced Markdown blocks:

````markdown
```python $[imports]
from calculator import add
```

```python $tests
@{imports}

def test_add():
    assert add(2, 3) == 5
```

```python $[*]
@{tests}
```
````

`$[*]` is optional. Without it, `$tests` is an implicit output section because no
other block references it.

### Block declarations

- The first info-string token is the language.
- A normal block ID begins with `$`, for example `$imports` or
  `${complex looping logic}`.
- `$[*]` marks the optional root block for the selected language. Allow at most one
  root per language; the root marker is not a normal referenceable ID.
- `$[id]` marks a declaration as an include-once macro. References still use `@`.
  This plan interprets the square-bracket form as a declaration property, not a
  reference-site operator.
- A trailing `+` marks an extension piece: `$trunc+` extends `$trunc`,
  `${long section}+` extends `${long section}`, and `$[id]+` extends `$[id]`. The
  `+` is not part of the ID.
- A plain duplicate ID is an error. An extension must have one matching base
  declaration, use the same language/role, and is concatenated into that logical block
  in source order. Root blocks cannot be extended.
- Store canonical IDs without `$`, brackets, or `+`; IDs are case-sensitive.
- A fenced block without an ID remains normal documentation/example code for external
  Markdown clients; it is not emitted by the harness.
- Retain the raw info string and source spans for parsing and diagnostics. The harness
  does not serialize or render Markdown, and does not need to round-trip the input.

The parser should recognize the special forms before ordinary IDs and emit precise
errors for malformed brackets, empty IDs, missing extension bases, or conflicting
roles. Other info-string metadata is not interpreted in v1.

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

- `@{id}` references the logical block whose declaration is `$id` or `$[id]`.
- A reference is recognized only on a line containing optional indentation,
  `@{...}`, and optional trailing whitespace.
- References resolve within the same Markdown document.
- After language aliases are canonicalized, a reference must target a block with the
  same language as its containing block.
- Ordinary macros recursively expand at every reference. The reference line is
  replaced by the referenced body, with the reference indentation applied to each
  expanded non-empty line.
- An include-once macro declared as `$[id]` may have at most one reachable reference
  during one output operation. A second reference is a hard error, reported with the
  original and duplicate reference locations; it must never be silently skipped.
  “Once” means one emitted expansion, not merely one resolver-cache entry. The first
  reference determines placement and indentation, so v1 should recommend once macros
  for top-level code.
- Extensions are aggregated before expansion, so every `@{trunc}` sees the base and
  all `$trunc+` pieces as one macro.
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

### Roots and complete-file emission

A root is optional, not forbidden. For one selected language:

1. If `$[*]` exists, emit its recursively expanded body and everything reachable from
   it through references. Named blocks outside that closure are unused: warn and skip
   them.
2. If `$[*]` does not exist, treat ordinary named blocks that are not referenced by
   another block as implicit output sections. Emit each section once, expanding its
   dependencies recursively. Include-once blocks (`$[id]`) are never implicit output
   sections; an unreferenced one gets an unused warning and is skipped.
3. A document with no root and no implicit section is invalid for emission, usually
   because its graph contains a cycle.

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

Because a document may contain Python and Rust examples, emission must select a target
language. A Python-first CLI may default to `python`, while the generic form remains
explicit:

```text
lit check docs/example.md
lit emit docs/example.md --language python
lit emit docs/example.md --language python | python
lit emit docs/example.md --language python > generated.py
```

A convenient file-only invocation may be an alias for Python emission, so
`cargo run -- path/to/md | python` works. It must validate the full document before
writing code, and diagnostics go to stderr so invalid input cannot produce a misleading
partial program on stdout.

## 3. Gaps to resolve before implementation

These are product decisions, not parser details. The recommendations below keep v1
small and predictable.

| Gap | Recommended v1 decision |
|---|---|
| Does `@` link to a block or expand its source? | Recursive macro expansion at the reference line. |
| Reference scope | Same file only in v1. Add project-wide references only after the local graph is stable. |
| Root declaration | Optional `$[*]`, at most one per selected language. |
| No-root behavior | Unreferenced ordinary blocks are implicit output sections; include-once macros are not. |
| Explicit-root behavior | Emit only the root's reachable closure; warn and skip unreachable named blocks. |
| Duplicate IDs | Error for plain duplicates. Only a trailing `+` may extend a base ID. |
| Macro extensions | Aggregate one base plus `$id+` pieces in source order before graph resolution. |
| Include-once macros | `$[id]` allows one reachable reference per output operation; multiple references are hard errors. Recommend top-level use because first-use indentation wins. |
| Unnamed fenced code | Documentation/example code only; never emitted automatically. |
| Output order | Stable topological graph validation plus source-order tie-breaking; recursive expansion controls inline placement. |
| Language selection | Emit one language per invocation. Default to Python only as a Python-first CLI convenience. |
| Test selection | Collect a configured/test-named Markdown file as one generated Python module from its root or implicit output sections. |
| Python test shape | Blocks contain normal pytest code, usually `def test_*` functions and fixtures. Direct top-level assertions are not a separate test-item model in v1. |
| Cross-language references | Reject them. A later explicit embedding mechanism can handle them. |
| Literal reference-like text | Define and test an escape before allowing reference-like text in executable blocks; do not silently rewrite it. |
| Cross-file references | Reserve `#{file-name}@{foreign-id}` as a possible future full-line macro syntax. Define path, quoting, language, and cycle rules before implementing it. |
| Info-string attributes | Preserve but do not interpret beyond language, ID, root, once, and extension markers. |
| Markdown containers | Support fenced blocks in normal GFM containers only after parser fixtures establish correct source lines; otherwise report unsupported cases explicitly. |
| Execution security | No sandbox in v1. Make execution explicit, inherit environment deliberately, and document that Markdown is executable code. |
| Python dependencies | Use the active interpreter/environment; dependency management is not part of the harness. |
| Failure locations | Give parse and graph errors precise Markdown locations. Defer traceback-to-Markdown mapping; retain enough source spans to add it later. |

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
  lit-core/       Markdown model, info strings, block graph, resolver, diagnostics
  lit-cli/        check/emit commands
  lit-python/     PyO3 module exposing the stable core operations
python/
  lit/            Thin Python pytest hook layer using the PyO3 module
examples/         Small Markdown documents exercising the contract
tests/            parser, resolver, CLI, and integration fixtures
```

Keep the core language-neutral, but do not build a large plugin framework before a
second language exists. The useful initial boundary is:

1. **Markdown front end** — parse fenced blocks while retaining source spans,
   language labels, IDs, body text, and document order.
2. **Block graph** — index named blocks and validate IDs.
3. **Reference resolver** — aggregate extension pieces, build dependency edges,
   discover explicit/implicit output sections, recursively expand macros, enforce
   include-once reference cardinality, perform stable graph validation/topological
   ordering, and report cycles.
4. **Backend/runner adapter** — accept a resolved source for one language. Python is
   the only output backend initially.
5. **CLI and bindings** — expose the same parse/resolve behavior without duplicating
   it in Python.

The core must not execute arbitrary code. It should return materialized source and
structured diagnostics. Retain block/source spans for future generated-line maps, but
do not make traceback remapping part of the v1 contract. The CLI or integration layer
owns process execution.

### Diagnostics

Every diagnostic should include, where available:

- Markdown path.
- Source line and column.
- Error kind: malformed declaration, duplicate ID, missing reference, cycle,
  language mismatch, unsupported backend, or execution failure.
- The reference chain for recursive resolution errors.
- Generated-source locations only when a later source-map-aware backend provides
  them.

Use stable diagnostic text or error codes so CLI and pytest tests do not depend on
fragile wording.

## 5. CLI scope

### `check`

Parse the document and validate every named block and every reference, without running
code. It should detect duplicate IDs, missing targets, cycles, malformed syntax,
invalid same-language references, and multiple reachable references to an include-once
macro.

### `emit`

Select the explicit `$[*]` root or infer rootless output sections, recursively expand
macros, validate include-once reference cardinality, and write the complete generated
file for one language to stdout. A requested output path or shell redirect may save it
for later execution, but no file is created beside the Markdown source by default.

The command must finish parsing and graph validation before writing generated code.
Parse/graph diagnostics go to stderr and return a non-zero status, so a pipeline does
not receive a partial program. `emit` does not need to emit or consume a Markdown
rendering, and v1 does not promise traceback-to-Markdown mapping.

Examples:

```text
lit emit docs/example.md --language python | python
lit emit docs/example.md --language python > generated.py
```

A Python-first shorthand may make `lit docs/example.md` equivalent to Python `emit`.

### Later `run`

A child-process `run` command can be added after `emit` is stable. It would be a thin
convenience wrapper around the same generated stdout, with explicit interpreter,
working-directory, environment, timeout, and debug-file options. It is not required
for v1.

Do not add project-wide discovery, dependency installation, caching, or watch mode to
this first CLI slice.

## 6. Pytest integration

The plugin should be a thin Python-facing adapter, not a second parser.
PyO3 exposes parsing and complete-file emission; Python code implements pytest hooks
and follows pytest's collection/execution conventions.

Recommended initial contract:

- Pytest considers `.md` files according to an explicit plugin option/configuration,
  preferably matching normal test-file patterns such as `test_*.md` or `*_test.md`.
- One Markdown test file becomes one generated Python module from its `$[*]` root or
  implicit output sections, with recursive macro expansion and include-once validation.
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

## 7. Rust/Cargo integration

Do this only after the resolver and Python workflow are stable.

1. Add `rust` language recognition and materialization tests.
2. Add a standalone command that emits resolved `.rs` source.
3. Choose one supported Cargo integration first: a small helper invoked from
   `build.rs` that watches Markdown inputs, writes generated files under `OUT_DIR`,
   and uses `include!` or a generated module.
4. Add Cargo tests where generated code contains ordinary `#[test]` functions.
5. Preserve `cargo test` failure locations as well as possible; document limits of
   Rust compiler spans through generated files.
6. Consider a Cargo subcommand only if the `build.rs` path proves insufficient.

Do not commit generated source to the Markdown project by default. `build.rs` must
emit rerun directives for every Markdown input and relevant configuration.

## 8. Execution phases

### Phase 0 — Freeze the small language contract

- Write fixture documents for declarations, braced IDs, `$[*]` roots, `$[id]` once
  macros, `+` extensions, recursive references, repeated references, cycles, missing
  IDs, duplicate IDs, mixed languages, and ordinary code fences.
- Decide the literal-reference escape and exact handling of nested Markdown containers.
- Decide supported Python aliases, default-language behavior, warning/strict-warning
  policy, and CLI exit-code conventions.
- Record the test-file collection convention and stdout/generated-module strategy.

**Exit condition:** fixtures and expected rooted/rootless macro output are agreed before
parser code is written.

### Phase 1 — Markdown parser and intermediate representation

- Initialize the Cargo workspace.
- Use `pulldown-cmark` (Rust module `pulldown_cmark`) as the Markdown front end.
- Configure `Parser::new_ext` with the required CommonMark/GFM options and use
  `into_offset_iter()` to retain source byte ranges.
- Parse fenced blocks with backtick and tilde fences, source spans, language, info
  string, body, and document order.
- Parse the language/ID convention and emit structured diagnostics.
- Add parser golden tests, including fences in Markdown containers if supported.

**Exit condition:** valid documents produce an accurate intermediate representation
with source spans, and malformed harness metadata fails with actionable locations. No
Markdown serializer or round-trip behavior is required.

### Phase 2 — Graph resolution and macro emission

- Aggregate base blocks and `+` extension pieces in source order.
- Index logical IDs and reject duplicate bases, missing extension bases, and role
  conflicts.
- Parse full-line `@{...}` references.
- Build the dependency graph, detect cycles, discover explicit/implicit output sections,
  and perform stable topological validation with source-order tie-breaking.
- Implement recursive expansion, indentation handling, and per-emission include-once
  reference counting; report duplicate reachable uses with both source locations.
- Preserve source spans for parse/graph diagnostics; defer generated-line traceback
  maps.
- Add rooted, rootless, repeated-reference, extension, once-macro, mixed-language,
  unused-block, and negative fixtures.

**Exit condition:** `check` validates a complete document and `emit` produces the
fixture-approved rooted or rootless complete file without modifying the input file.

### Phase 3 — Python CLI

- Add Python language aliases and selected-language validation.
- Implement `check` and `emit`, with Python as the default shorthand where practical.
- Buffer generated output until parsing and graph validation succeed.
- Verify output by piping it to Python and by redirecting it to a file; leave process
  execution and traceback remapping to later commands.
- Test parse failures, graph failures, stable output, mixed-language documents, and
  non-Python emission requests.

**Exit condition:** a clean checkout can emit the documented Python example and run it
with `lit ... | python` without selecting a root.

### Phase 4 — Documentation and workflow validation

- Document the syntax and the distinction between render-only and executable blocks.
- Add examples that render correctly on GitHub and in VS Code without preprocessing.
- Document the security model, language selection, environment behavior, IDs,
  dependency ordering, and limitations.
- Test that emission does not change Markdown or create repository artifacts unless an
  explicit output path is requested.

**Exit condition:** a new user can read the Markdown on GitHub and emit/run its Python
examples locally using the documented pipe command.

### Phase 5 — PyO3 and pytest plugin

- Expose the smallest stable core API needed by the plugin.
- Build the Python package and thin pytest hooks.
- Implement opt-in `.md` collection and whole-file Python emission.
- Preserve pytest fixtures/discovery through generated-module or custom-collector
  integration.
- Add integration tests for collection, multiple Markdown modules, dependency order,
  failures, parse/graph locations, and plugin-disabled behavior.

**Exit condition:** `pytest` can collect and run a documented Markdown test file in a
clean environment; runtime locations may initially refer to generated files.

### Phase 6 — Rust backend and Cargo integration

- Implement Rust materialization without changing the core reference model.
- Validate generated code with `rustfmt`/`cargo check` where available.
- Add the `build.rs`/`OUT_DIR` integration and rerun behavior.
- Add end-to-end Cargo tests and document generated-source debugging.

**Exit condition:** `cargo test` executes tests sourced from Markdown without a manual
weaving step or checked-in generated files.

## 9. Acceptance criteria

The MVP is complete when:

- Original Markdown remains the documentation consumed by ordinary GFM tools.
- A named block has an unambiguous language and ID.
- An optional `$[*]` root emits its reachable macro closure; without a root, implicit
  output sections produce the complete file.
- Recursive references expand correctly, duplicate reachable references to include-once
  macros fail hard, and extensions concatenate in source order.
- Missing, duplicate, malformed, cross-language, and cyclic references fail before
  code is written, with Markdown source locations.
- Unnamed code blocks are not emitted accidentally; rooted unreachable blocks warn and
  are skipped.
- Python code can be checked, emitted, piped to Python, and saved with a redirect.
- Generated artifacts are explicit stdout/output-path results, never implicit repository
  output.
- Core tests cover parser, graph ordering, CLI failures, and execution-boundary
  documentation. Traceback mapping is a later enhancement.

Pytest and Cargo support are post-MVP milestones, not prerequisites for proving the
Markdown/block model.

## 10. Main risks

- **Reference syntax collision:** Python decorators are the clearest reason to keep
  braced, full-line references in v1.
- **Macro/output ambiguity:** explicit roots, implicit sections, recursive expansion,
  and include-once behavior need precise fixtures. Do not silently infer a global
  exactly-once policy for ordinary macros.
- **Extension semantics:** aggregate `+` pieces before graph resolution so references,
  cycle checks, and warnings operate on logical blocks rather than physical fences.
- **Test-module behavior:** freeze how Markdown filenames opt into pytest collection and
  how generated modules are named before plugin implementation.
- **Source-map quality:** stdout pipes and generated files defer traceback mapping; keep
  source spans and add mappings only after the emission contract is stable.
- **Markdown edge cases:** parser behavior can diverge from GitHub rendering; use
  pulldown-cmark's event offsets and fixture behavior that matters to the project.
- **Execution safety:** parsing Markdown is safe, running it is not. Require explicit
  commands and document inherited environment/process permissions.
- **Premature genericity:** keep language-independent graph logic, but implement only
  Python execution until a second backend exposes real common requirements.
