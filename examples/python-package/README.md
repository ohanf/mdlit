# mdlit Python package example

This is a small complete package whose pytest module is written in Markdown.
The package uses a local uv path source for the repository's `pytest-mdlit` plugin:

```toml
[tool.uv.sources]
# Keep the local Python plugin live during development.
pytest-mdlit = { path = "../..", editable = true }
```

From this directory:

```text
uv run --locked --reinstall-package pytest-mdlit pytest
```

The reinstall flag refreshes the editable PyO3 package when ignored native build
artifacts have been cleaned. The pytest configuration enables `--mdlit`, so
`tests/test_math.md` is collected
as an ordinary pytest module. The repository root must remain two directories above
this example so the path source resolves.
