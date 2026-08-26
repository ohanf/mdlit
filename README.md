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
mdlit emit examples/basic.md --language python | python
mdlit emit examples/basic.md --language python > generated.py
mdlit run examples/basic.md --interpreter python3 --cwd .
```

`stdout` contains generated source only. Parse and graph diagnostics, plus warnings,
go to `stderr`. Emission does not execute code or create files beside the Markdown
source. Piping generated output to Python runs it with the caller's existing
interpreter and environment. Use `--deny-warnings` on `check` or `emit` when warnings
must fail CI; denied warnings never produce generated stdout.

`run` is retained in this checkout for compatibility, but is a legacy command slated
for removal. The language-neutral workflow is `emit` followed by a caller-controlled
pipe or integration-specific runner.

## Local syntax

The first info-string token is a language. A `$name` declaration makes a block
referenceable; `@{name}` on a complete line expands it at that location.

````markdown
```python $imports
from operator import add
```

```python $main
@{imports}
print(add(2, 3))
```
````

Without `$[*]`, ordinary named blocks that no named block references are implicit
output sections. A `$[*]` block is an explicit root and emits only its reachable
closure, warning about named blocks outside that closure. `$[name]` declares an
include-once block, and `$name+` / `${name}+` append source-order extension pieces to
a base declaration. `check` validates all named blocks and references; `emit` applies
include-once cardinality to its selected output closure.

Unnamed fenced blocks remain documentation/example code and are never emitted.

The initial CLI backend is Python. The core parser and resolver retain source spans
and support language-specific graphs so later backends can reuse the same API.

## Python workflow and security

[`examples/pytest.md`](examples/pytest.md) shows ordinary pytest functions, helper
macros, an explicit `$[*]` root, and an extension piece. GitHub and VS Code display
that file as normal Markdown; they do not expand `@{...}` references or execute its
fenced blocks.

`check` and `emit` never execute generated code. `run` is the explicit execution
boundary: it materializes the selected source, pipes it to the chosen interpreter,
and inherits that process's environment and permissions. The default interpreter is
`python3`; select another command with `--interpreter` and its working directory with
`--cwd`. Running Markdown can execute arbitrary code, just like running a Python file.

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
inputs, `tests/fixtures/expected` contains generated-source goldens, and
`tests/python` contains installed-package pytest integration tests.
