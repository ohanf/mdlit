# Implementation Tasks

This file turns `plan.md` into an implementation sequence. Earlier tasks are
intentionally concrete because they establish the language contract. Later tasks stay
shorter and should be split again after the core emitter is working.

## Working rules

- Add or update a fixture before changing resolver behavior.
- Keep generated code out of the repository unless a fixture explicitly stores expected
  output.
- Keep parsing, graph resolution, and code emission separate from code execution.
- `stdout` is generated source only. Diagnostics and warnings go to `stderr`.
- After each task, run the relevant `just` recipe, unit tests, and the smallest
  end-to-end command.
- Keep common repository operations in the root `Justfile`; do not make contributors
  memorize long Cargo command lines.
- Historical ordering rule: do not start cross-file references or Rust/Cargo integration
  until the local Python `check`/`emit` loop is stable. The original local Python and
  pytest milestones are now complete; new work must update both `README.md` (current
  behavior) and `plan.md`/this file (future work) when contracts change.

## Current baseline

The language-neutral output planning, multi-language `-o` support, single-language
inference, removal of `--language`, removal of legacy `run` (Tasks 18–21), CLI
modernization with `clap` and self-documentation (`--list-warnings`, `--list-diagnostics`)
(Task 22), rich diagnostic reporting with `codespan-reporting`, contextual carets/labels,
and fixture reorganization into `valid/` and `invalid/` subdirectories (Task 23), and
extended inline-TOML metadata with separator support (Task 24) are fully implemented,
tested, and documented in `README.md`.

**Next:** diagnostic explanation command (Task 23b), document-level YAML frontmatter
(Task 24b), inspection artifacts (Task 25), and workspace metadata unification & publishing
readiness (Task 26).

## Phase 1 — Basic check/emit vertical slice

The first milestone intentionally supports only one language, ordinary `$id` blocks,
full-line `@{id}` references, and rootless implicit output sections. It does not wait
for `$[*]`, once macros, extensions, or pytest.

### 1. Establish the first executable fixtures

- [x] Add `examples/basic.md` containing:
  - a Python helper block declared as `$imports`;
  - a block declared as `$main` that references it with `@{imports}`;
  - an unreferenced block that should be the implicit output section.
- [x] Add an expected generated-source fixture, for example
  `tests/fixtures/expected/basic.py`, showing dependency expansion and output order.
- [x] Add invalid fixtures for a missing reference, a duplicate plain ID, and a
  reference cycle.
- [x] Write down the first CLI contract:

  ```text
  mdlit check FILE
  mdlit emit FILE --language python
  mdlit emit FILE --language python | python
  ```

  Require `--language` initially, even though Python is the first backend.
- [x] Define expected exit status and `stderr` behavior for each invalid fixture.

**Done when:** a reviewer can understand the initial semantics from fixtures alone.

### 2. Bootstrap the Rust workspace

- [x] Create a Cargo workspace with `crates/mdlit-core` and `crates/mdlit-cli`.
- [x] Make `mdlit-core` a library and `mdlit-cli` the binary package exposing the `mdlit`
  command.
- [x] Add a root `Justfile` with at least `fmt`, `fmt-check`, `check`, `test`, `lint`,
  and `ci` recipes. Make `ci` run formatting checks, compilation, tests, and linting.
- [x] Add a CLI integration-test location that can invoke the binary against temporary
  Markdown files.
- [x] Add `pulldown-cmark` as the Markdown dependency; the Rust module is imported as
  `pulldown_cmark`.
- [x] Keep other dependencies minimal. Do not make a regex scanner the long-term
  parser.

**Done when:** an empty `check`/`emit` command builds and the workspace test command
runs from a clean checkout.

### 3. Parse fenced Markdown blocks

Implement the smallest useful front end in `mdlit-core` using pulldown-cmark's event
stream.

- [x] Construct the parser with `Parser::new_ext` and the selected GitHub/CommonMark
  extension options.
- [x] Use `into_offset_iter()` so each relevant event retains a source byte range for
  later line/column diagnostics.
- [x] Parse fenced code blocks and retain, for each block:
  - raw info string;
  - first language token;
  - body text with line boundaries;
  - source line/column or byte span;
  - source-order index.
- [x] Support both backtick and tilde fences supported by the chosen Markdown parser.
- [x] Preserve unnamed fenced blocks in the document model, but mark them
  non-emitting.
- [x] Do not implement a Markdown serializer or round-trip test. Source spans are for
  diagnostics, not for reproducing the input.
- [x] Add parser tests for ordinary prose, adjacent fences, empty blocks, and code that
  contains backticks internally.

**Done when:** the parser can identify the blocks in `basic.md` without inspecting
Markdown with ad hoc regular expressions.

### 4. Parse basic declarations and references

- [x] Represent a basic named block with canonical ID, language, body, span, and order.
- [x] Parse `python $name` and `python ${name with spaces}`; store the canonical name
  without `$` or braces.
- [x] Treat a fence with no `$` ID as render-only/non-emitting.
- [x] Reject empty or malformed basic IDs and plain duplicate IDs with source locations.
- [x] Recognize a reference only when a line consists of optional indentation,
  `@{id}`, and optional trailing whitespace.
- [x] Keep the reference span and indentation. Do not resolve references inside prose,
  arbitrary inline code, or non-line-only text.
- [x] Canonicalize the initial Python aliases chosen by the implementation; record the
  raw language token for diagnostics.
- [x] Add unit tests for braced reference names with spaces, whitespace, repeated
  references, and reference-like text that is not a complete reference line.

**Done when:** the intermediate representation distinguishes declarations, reference
occurrences, and ordinary Markdown code fences.

### 5. Implement the basic local resolver

Use a graph plus recursive expansion rather than concatenating blocks in source order.

- [x] Index named blocks by canonical `(language, id)`.
- [x] Create a dependency edge for every reference and reject missing targets and
  cross-language targets.
- [x] Detect cycles with a DFS active stack and report the complete ID chain.
- [x] Define rootless output sections as named blocks that are not referenced by another
  named block in the selected language.
- [x] Recursively expand each output section. Replace each reference line with the
  referenced body and apply the reference line's indentation to each non-empty
  expanded line.
- [x] Do not emit a referenced dependency as a separate block. Emit each implicit
  output section once, in source order; expansion determines dependency placement.
- [x] Memoize unindented expansion only if it does not lose source locations or alter
  repeatable macro behavior. Ordinary macros may expand at every reference.
- [x] Buffer the complete result in memory before returning it, so later CLI code cannot
  write partial source after a resolution error.

**Done when:** the basic fixture produces the expected Python source, including a
helper that appears at the reference site, and all invalid fixtures fail before source
emission.

### 6. Implement `check`

- [x] Read one Markdown file and parse all fenced blocks.
- [x] Validate every named block and every reference in the document without executing
  generated code.
- [x] Report missing IDs, duplicate IDs, cycles, malformed declarations, and language
  mismatches with `path:line:column` locations.
- [x] Keep success output empty or deliberately terse; send diagnostics to `stderr`.
- [x] Add CLI tests for success, each invalid fixture, unreadable files, and invalid
  command arguments.

**Done when:** `mdlit check examples/basic.md` succeeds and every invalid fixture returns
non-zero with a useful location.

### 7. Implement `emit`

- [x] Accept `FILE --language LANGUAGE`.
- [x] Run the same parse and graph validation used by `check` before writing anything.
- [x] Emit only generated source on `stdout`; send errors to `stderr` and return
  non-zero without partial source.
- [x] Emit rootless sections using the basic resolver's source-order policy.
- [x] Add golden-output tests comparing exact bytes, including final newline behavior.
- [x] Add an integration test equivalent to:

  ```text
  mdlit emit examples/basic.md --language python | python
  ```

**Done when:** the first vertical slice can validate, emit, pipe to Python, and save
its output with shell redirection.

## Phase 2 — Freeze and extend local semantics

Do not add these features until Phase 1 fixtures and command behavior are reliable.
Each feature must add valid, invalid, and interaction fixtures.

### 8. Make ordering deterministic

- [x] Formalize graph direction and stable topological ordering.
- [x] Use source order as the tie-breaker among eligible independent sections or
  dependencies.
- [x] Verify that recursive macro placement remains intact; a global topological
  concatenation must not replace inline expansion.
- [x] Add fixtures where a dependency appears later in the Markdown than its use.

### 9. Add the optional `$[*]` root

- [x] Parse one root marker per selected language.
- [x] Emit only the root's reachable macro closure when it exists.
- [x] Warn and skip named blocks outside that closure.
- [x] Reject root extensions and multiple roots for one language.
- [x] Preserve rootless implicit-section behavior when no root is present.

### 10. Add single-use macros (`$[id]`)

- [x] Parse `$[id]` and its extension form `$[id]+`.
- [x] Keep references in the existing `@{id}` form.
- [x] Count references for each single-use macro, including references inside nested
  macros and extension pieces. `check` should validate the whole document; `emit`
  should validate its selected output closure before writing.
- [x] Make a second reference in the validated scope a hard error; report both source
  locations and never silently skip the later use.
- [x] Warn and skip an unreferenced single-use macro in rootless output.
- [x] Test first-use placement, nested use, duplicate use, cycles, and mixed roots.

### 11. Add extending macros

- [x] Parse `$name+` and `${name}+` as extension pieces; `+` is not part of the ID.
- [x] Require one matching base declaration and matching language/role.
- [x] Aggregate base and extension bodies in physical source order before resolving
  references.
- [x] Reject plain duplicate bases, missing bases, conflicting once/root roles, and
  root extensions.
- [x] Ensure references target the aggregated logical block, not individual pieces.

### 12. Improve diagnostics and warnings

- [x] Introduce stable diagnostic categories/codes for parse errors, graph errors,
  warnings, and CLI failures.
- [x] Include reference chains for missing IDs and cycles.
- [x] Make unused-block warnings deterministic and test their `stderr` output.
- [x] Add an opt-in strict-warning/deny-warning mode only after ordinary warning
  behavior is stable.
- [x] Retain source spans for future generated-line mapping, but do not block emission
  on traceback remapping.

### 13. Complete Markdown and language handling

- [x] Add parser fixtures for nested Markdown containers, varying fence lengths, CRLF,
  Unicode text, and info-string whitespace.
- [x] Confirm that the selected parser's block spans and code bodies match the behavior
  needed from GitHub-style Markdown.
- [x] Support the initial Python language aliases and reject unsupported emit languages
  clearly.
- [x] Test documents containing multiple languages; emit one selected language per
  invocation.

**Phase 2 exit condition:** the local syntax is documented by fixtures and the emitter
handles roots, recursive macros, single-use macros, extensions, ordering, warnings,
and mixed-language documents deterministically.

## Phase 3 — Python workflow and packaging

These tasks should remain small until the local emitter is proven.

### 14. Document the Python workflow

- [x] Add examples showing normal pytest functions, helper macros, roots, and extensions.
- [x] Document that GitHub/VS Code display source Markdown and do not expand `@{...}`.
- [x] Document the security boundary: emitting is not execution; piping to Python runs
  arbitrary generated code in the caller's environment.

### 15. (Historical) Add an optional Python `run` convenience command

- [x] Wrap `emit` with an explicitly selected interpreter and working directory.
- [x] Forward process status and streams; add timeout/debug-file behavior only if needed.
- [x] Leave traceback-to-Markdown mapping as a later feature.

### 16. Build the pytest integration

- [x] Define opt-in `.md` collection patterns.
- [x] Generate one ordinary Python module per Markdown test file from its root or
  implicit output sections.
- [x] Preserve normal pytest discovery, fixtures, and module behavior.
- [x] Start with generated-file runtime locations; add Markdown mapping later.
- [x] Add PyO3 bindings only around the stable core API and package the thin Python
  pytest shim separately.

**Phase 3 exit condition:** a clean environment can install the package and run a
Markdown pytest module using normal pytest conventions.

## Phase 4 — Current-state documentation and next contract

This phase bridges the usable Python baseline to the next plan revision. Keep
`README.md` current-only, keep design decisions in `plan.md`, and mark each contract
change here only after tests and CLI behavior agree.

### 17. Make documentation ownership explicit

- [x] State in `README.md` that it documents the current checkout.
- [ ] Audit README examples against the shipped CLI and supported compact syntax.
- [ ] Keep future inferred-output, TOML-metadata, and inspection features out of the
  current-state guide until implemented.
- [ ] Add links from README to the relevant plan/tasks sections without duplicating the
  roadmap.

### 18. Add fixtures for language-neutral output

Before changing resolver or CLI behavior, establish fixture coverage for the inferred
output contract described in `plan.md` §2 "Roots, language inference".

- [x] Add a single-language document with no `--language` flag: emit should infer the
  language from named/root blocks and produce the expected source on stdout.
- [x] Add a multi-language document (e.g. Python + Rust blocks, each with their own
  implicit output sections) and expected per-language golden outputs. This document
  should error without `-o` and succeed with `-o`, producing one suffixed file per
  language.
- [x] Add an unknown-language document (e.g. `lua` blocks) and verify it emits with a
  warning and uses a safe language-tag suffix (`.lua`) with `-o`. The stream must
  still materialize; only the suffix/backend is unknown.
- [x] Add a suffix-collision fixture: two languages that would produce the same output
  filename and verify deterministic disambiguation or a clear error.
- [x] Add a language-neutral root fixture: `$[*]` with no language label, referencing
  blocks from multiple languages, producing one mixed stream with no language suffix.
- [x] Add negative fixtures: neutral root combined with a language-specific root for
  the same language (rejected per plan), and a multi-language document without `-o`
  (error before stdout).
- [x] Add expected `stderr` warnings/errors for each negative and unknown-language case.

**Done when:** a reviewer can read the fixtures and understand the complete inferred
output contract without consulting `plan.md`.

### 19. Add output-plan API to mdlit-core

Expose the internal `Graph::output_plan` and `Graph::languages` as a public
language-neutral planning API. The core resolver is already language-agnostic; this
task makes that capability available to the CLI and PyO3 layers.

- [x] Add a public `OutputPlan` struct (or rename/re-export the existing internal one)
  that describes the planned output streams: one entry per inferred language, each with
  its resolved source, language tag, and warnings.
- [x] Add a public `plan_outputs(document: &Document) -> Result<Vec<OutputPlan>, LitError>`
  (or equivalent) that builds the graph once and plans all language-specific streams,
  including the neutral aggregate if present. This replaces per-language
  `emit_document` for multi-language use.
- [x] Add a canonical suffix map, initially `python -> .py`, `rust -> .rs`. Unknown
  languages should return their lowercase tag as the suffix (e.g. `lua -> .lua`) and
  attach a warning diagnostic.
- [x] Detect and report suffix collisions between planned outputs deterministically.
- [x] Add unit tests in `resolve.rs` exercising: single-language plan, multi-language
  plan, unknown-language warning, neutral-root plan, and the negative cases from the
  fixtures.
- [x] Keep the existing `emit_document(document, language)` as a convenience wrapper
  that calls the new plan API for one language, preserving backward compatibility until
  callers migrate.

**Done when:** `cargo test` passes and the new API can produce output for every
fixture from task 18 without a caller-supplied language string.

### 20. Remove `--language` from CLI and PyO3/pytest flows

With the output-plan API available, remove the explicit language flag from all
user-facing surfaces. This corresponds to `plan.md` §5 "CLI scope" — the target CLI
has no `--language`.

- [x] Replace `require_python_language` in `main.rs` with a call to the output-plan API.
  `emit` with one inferred language writes to stdout; with multiple languages, require
  `-o` or error.
- [x] Implement `-o` optional-basename behavior: no value uses the Markdown file stem;
  explicit value uses that basename. Append the canonical suffix per language.
- [x] Update `check` to validate all languages in the document without requiring
  `--language`.
- [x] Update the PyO3 `emit` function: either remove the `language` parameter (breaking
  change) or make it optional with `None` meaning "infer". The pytest plugin currently
  hardcodes `"python"` — update `_emit_markdown` to call the new API and request the
  Python stream specifically, or to infer.
- [x] Update the pytest plugin to use the inferred output when a document has exactly
  one Python stream, or reject mixed-language documents with a clear collection error.
- [x] Update all CLI integration tests: remove `--language python` arguments, add tests
  for inferred single-language stdout, multi-language `-o`, multi-language-without-`-o`
  failure, unknown-language warnings, and suffix behavior.
- [x] Update `README.md` to remove `--language` from all examples and document the
  inferred output behavior.
- [x] Verify `examples/wc.md` emits correctly with `mdlit emit examples/wc.md` (single
  C-language document, stdout) once the language gate is removed.

**Done when:** no `--language` flag exists in `mdlit --help`, the pytest plugin collects
Markdown tests without a hardcoded language, and all fixtures pass.

### 21. Remove legacy `run` command and tests

Per `plan.md` §5 "Execution boundary": the target CLI has no general `run` command.
With inferred output available, `emit` plus a caller-controlled pipe is the execution
workflow.

- [x] Remove `run` subcommand parsing, `parse_run_arguments`, `run_source`,
  `--interpreter`, and `--cwd` from `main.rs`.
- [x] Remove the `run-failure.md` fixture and all `run`-specific CLI tests.
- [x] Remove `run` from the usage/help text.
- [x] Update `README.md`: remove all `run` references, document `emit ... | python` as
  the execution workflow.
- [x] Verify that no PyO3 or pytest code depends on `run`.

**Done when:** `mdlit run` produces "unknown command" and all tests pass.

### 22. Adopt `clap` for CLI management and add diagnostic discovery

- [x] Add `clap = { version = "4", features = ["derive"] }` to `crates/mdlit-cli/Cargo.toml`.
- [x] Model CLI structure using derive macros: `check` and `emit` subcommands, `-o [BASENAME]`,
  and `--deny-warnings`.
- [x] Implement short `-h` (concise synopsis) and long `--help` (full descriptions and
  workflow examples).
- [x] Implement top-level `--list-warnings` / `--list-diagnostics` flag that prints the
  diagnostic code dictionary (`MDLIT001`–`MDLIT017`) and exits with 0.
- [x] Ensure all CLI integration tests pass with zero behavior regressions.

### 23. Make diagnostics configurable

- [x] Integrate `codespan-reporting` (v0.13) with primary carets and contextual messages
  (`ID re-declared here`, `referenced again here`, `duplicate root declared here`).
- [x] Add secondary labels for related locations (e.g. `the first base declaration is here`,
  `block declared as include-once here`, `the first reachable reference is here`).
- [x] Implement automatic terminal detection: emit colored Unicode box drawing on interactive
  TTY terminals (`is_terminal()`), and suppress color cleanly on pipes, file redirects,
  and under `NO_COLOR=1`.
- [x] Add boolean `diagnostic_spans` configuration and CLI `--no-diagnostic-spans`; the
  concise mode strictly emits single-line diagnostics (`{path}:{line}:{column}: {severity}[{code}]: {message}`).
- [x] Reorganize test fixture documents into `tests/fixtures/documents/valid/` and
  `tests/fixtures/documents/invalid/`, adding `large-gap.md` (testing distant line folding `·`)
  and `multiple-errors.md`.
- [x] Add portable `Justfile` recipe `show-invalid` (and alias `check-invalid`) to run `check`
  across all invalid fixtures.

### 23b. Add diagnostic explanation command (`mdlit explain`)

- [x] Implement `mdlit explain <CODE>` (e.g. `mdlit explain MDLIT003`).
- [x] Map each diagnostic code (`MDLIT001` through `MDLIT012` for errors, `MDLIT101` through `MDLIT103` for warnings) to an in-depth explanation:
  rule summary, architectural rationale, erroneous Markdown example, and resolution steps.
- [x] Support color/markdown formatting in terminal output while respecting `NO_COLOR=1`.
- [x] Add CLI tests verifying `mdlit explain <VALID_CODE>` succeeds and `mdlit explain <UNKNOWN>`
  reports an unknown code error.

### 24. Add extended inline-TOML metadata

- [x] Add valid/invalid fixtures for required string `id`, `append`, `once`, and `sep`.
- [x] Parse standard TOML string escapes, warn on unknown fields, and reject invalid
  types, malformed tables, empty IDs, invalid separators, and role conflicts.
- [x] Preserve compact `$id`, `$[id]`, and `+` shorthand as equivalent simple forms.
- [x] Apply each extension separator between aggregated pieces before reference
  expansion, with exact-output tests.

### 24b. Add document-level YAML frontmatter configuration

- [x] Parse optional opening `---` YAML frontmatter block at byte offset 0 of Markdown documents.
- [x] Extract `mdlit:` namespace configuration: `output` (default output file), `language`,
  `deny_warnings`, and `extensions` mapping behind default feature `frontmatter`.
- [x] Integrate with `emit`: use `mdlit.output` as the default destination when `-o` is omitted
  and the document contains an explicit or inferred single stream.
- [x] Integrate with `check`: respect document-level `deny_warnings`.
- [x] Ensure external frontmatter keys (`title`, `description`, `author`) are preserved or
  ignored without warnings.
- [x] Add unit and CLI integration tests with valid/invalid frontmatter fixtures.

### 25. Add optional inspection artifacts

- [ ] Choose source-native visible-ID conventions or document the standard-GFM limit.
- [ ] Add opt-in index/TOC output listing IDs, languages, roles, locations, and source
  links without rewriting Markdown.
- [ ] Add opt-in Mermaid and DOT graph output with stable node IDs and reachability.

### 26. Unify workspace metadata and configure packaging & release

- [ ] Define root `[workspace.package]` in `Cargo.toml` (`version`, `edition`, `license`,
  `repository`, `homepage`, `authors`, `readme`).
- [ ] Inherit workspace package fields across `crates/mdlit-core`, `crates/mdlit-cli`, and
  `crates/mdlit-python`.
- [ ] Add explicit version constraints to inter-crate path dependencies (`mdlit-core = { version = "...", path = "..." }`).
- [ ] Set `publish = false` on `crates/mdlit-python`.
- [ ] Add root `LICENSE` file and ensure crate packaging includes required assets.
- [ ] Validate dry-run packaging with `cargo publish --dry-run` for `mdlit-core` and `mdlit-cli`.
- [ ] Set up GitHub Actions CI/CD release workflow for crates.io and PyPI multi-platform
  wheels via `maturin-action` and Trusted Publishing.

**Phase 4 exit condition:** the README describes only shipped behavior, while the
new metadata, inferred-output, diagnostics, and inspection contracts are fixture-backed
and reflected accurately in `plan.md`.

## Phase 5 — Future cross-file, backend, and project integration

Keep these tasks intentionally high-level. Split them after the inferred-output and
Python workflows expose real shared requirements.

### 27. Cross-file references

- [ ] Specify and fixture `#{file-name}@{foreign-id}`.
- [ ] Define relative-path resolution, quoting, path safety, language matching, cache
  scope, and cross-file cycle diagnostics.
- [ ] Extend the dependency graph across documents without changing local syntax.

### 27b. Multi-file / directory tree emission and project configuration

- [ ] Add `mdlit emit --project [DIR]` to materialize an entire directory tree of literate
  documents.
- [ ] Support directory output (`-o out_dir/`) preserving relative file hierarchy or
  respecting document frontmatter (`mdlit.output`).
- [ ] Design and implement an optional `mdlit.toml` project manifest for centralizing input
  globs, output destinations, and language mappings across large multi-document projects.
- [ ] Ensure atomic whole-project emission: if any document fails validation, no partial
  files are written.

### 28. Add backend consumers when justified

- [ ] Add another materialization or execution consumer only when a real workflow
  requires it; do not make a specific language backend a product prerequisite.
- [ ] Validate that consumer's native syntax/tooling without changing the core graph
  or reference model.
- [ ] Resolve consumer-specific source-location issues in the integration layer.

### 29. Native build-system integration

- [ ] Provide a native build-system adapter (for this repository, likely `build.rs` and
  `OUT_DIR`) that watches Markdown inputs.
- [ ] Generate consumer source without checked-in generated files.
- [ ] Add end-to-end build tests and rerun behavior before considering a project-specific
  subcommand.

### 29b. Python setuptools / PEP 517 build extension

- [ ] Provide a `setuptools` build extension or lightweight PEP 517 build hook to emit
  Python files from Markdown during wheel packaging.
- [ ] Scan configured Markdown source files (under `src/` or explicit globs) and materialize
  `.py` files into the wheel build tree (`build/lib/...`) on the fly during `pip install`
  or `uv build`.
- [ ] Enable publishing pure Python wheels directly to PyPI from literate Markdown sources
  with zero checked-in generated `.py` files.
- [ ] Add integration tests verifying that emitted wheels install and run in clean virtual
  environments without requiring `mdlit` at runtime.

### 30. Dogfood the native build path

- [ ] Move the Rust source for the PyO3 Python bindings into Markdown blocks as the
  first concrete consumer, if the native build path remains Cargo-based.
- [ ] Generate those bindings through the stable materializer and native build
  integration, while keeping core/bootstrap sources outside the generated path.
- [ ] Run package and pytest tests against the dogfooded bindings and retain useful
  Markdown source locations.

### 31. Hardening and production maintenance

- [ ] Add performance measurements for large documents and deeply recursive graphs.
- [ ] Add fuzz/property tests for declaration and reference parsing where useful.
- [ ] Define compatibility policy for Markdown parser, Python, pytest, and Rust versions.
- [ ] Add generated-source debugging and, only when justified, source-map traceback
  translation.

### 32. Literate Spec-as-Code methodology and agent skills

- [ ] Author a comprehensive guide on the Literate "Spec-as-Code" methodology: combining
  spec-driven development with executable implementations to eliminate spec rot.
- [ ] Create an agent skill (`skills/mdlit/SKILL.md`) providing instructions,
  grammar reference, CLI invocation patterns, and diagnostic self-healing rules for AI
  assistants.
- [ ] Document the iterative agent loop: edit spec Markdown -> `mdlit check` -> query
  `mdlit explain` if errors occur -> run tests (`pytest`) -> commit.

## Definition of done for the current usable baseline

- [x] `check` validates a Markdown document without executing code.
- [x] `emit FILE --language python` produces a complete source file on `stdout`.
- [x] Recursive references, optional roots, single-use macros, and extensions have
  deterministic tested behavior.
- [x] Parse and graph failures identify Markdown locations.
- [x] GitHub/VS Code can display the original Markdown without preprocessing.
- [x] No generated documentation or implicit repository artifacts are required.
