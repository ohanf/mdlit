fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

check:
    cargo check --workspace --all-features

test:
    cargo test --workspace --all-features

python-sync:
    uv sync --locked
    uv run --locked maturin develop --release

python-test: python-sync
    uv run --locked pytest tests/python

python-example-test:
    cd examples/python-package && uv run --locked --reinstall-package pytest-mdlit pytest

lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

update-locks:
    cargo check --workspace --all-features
    uv lock
    cd examples/python-package && uv lock

ci: fmt-check check test python-test python-example-test lint

wc *files='wc.c':
  cargo run -q -- emit examples/external-converted/wc.md > wc.c && gcc wc.c -o wc && ./wc {{files}} && rm wc.c wc

show-invalid:
    @for f in tests/fixtures/documents/invalid/*.md; do \
        [ -f "$f" ] || continue; \
        echo "$f"; \
        cargo run -q -- check "$f" || true; \
        echo ""; \
    done

alias check-invalid := show-invalid
