"""Opt-in pytest collection for Markdown test modules."""

from __future__ import annotations

import fnmatch
import hashlib
import importlib.util
import sys
from pathlib import Path

import pytest


_DEFAULT_PATTERNS = ("test_*.md", "*_test.md")


def pytest_addoption(parser: pytest.Parser) -> None:
    group = parser.getgroup("mdlit")
    group.addoption(
        "--mdlit",
        action="store_true",
        dest="mdlit",
        help="collect Markdown files matching mdlit_patterns",
    )
    parser.addini(
        "mdlit",
        type="bool",
        default=False,
        help="enable collection of configured Markdown test files",
    )
    parser.addini(
        "mdlit_patterns",
        type="args",
        default=list(_DEFAULT_PATTERNS),
        help="shell-style filename patterns collected as mdlit Markdown tests",
    )


def _collection_enabled(config: pytest.Config) -> bool:
    return bool(config.getoption("mdlit", default=False) or config.getini("mdlit"))


def _matches_pattern(path: Path, config: pytest.Config) -> bool:
    patterns = config.getini("mdlit_patterns") or list(_DEFAULT_PATTERNS)
    return any(fnmatch.fnmatch(path.name, pattern) for pattern in patterns)


def pytest_collect_file(
    file_path: Path, parent: pytest.Collector
) -> pytest.Collector | None:
    config = parent.config
    if not _collection_enabled(config) or not _matches_pattern(file_path, config):
        return None
    return MarkdownModule.from_parent(parent, path=file_path)


def _emit_markdown(path: Path) -> str:
    try:
        from . import _native
    except ImportError as error:
        raise RuntimeError(
            "mdlit native extension is unavailable; run `uv sync` or install pytest-mdlit"
        ) from error

    return _native.emit(str(path), path.read_text(encoding="utf-8"), "python")


def _package_parts(path: Path) -> list[str]:
    parts: list[str] = []
    directory = path.parent
    while (directory / "__init__.py").is_file():
        parts.insert(0, directory.name)
        directory = directory.parent
    return parts


def _package_import_root(path: Path) -> Path:
    directory = path.parent
    while (directory / "__init__.py").is_file():
        directory = directory.parent
    return directory


def _write_generated_module(
    config: pytest.Config, source_path: Path, source: str
) -> tuple[Path, str]:
    cache_directory = Path(str(config.cache.mkdir("mdlit")))
    digest = hashlib.sha256(
        source_path.as_posix().encode("utf-8") + b"\0" + source.encode("utf-8")
    ).hexdigest()[:20]
    generated_path = cache_directory / f"module-{digest}.py"
    generated_path.write_text(source, encoding="utf-8")

    package = _package_parts(source_path)
    if package:
        module_name = ".".join([*package, source_path.stem])
    else:
        module_name = f"_mdlit_generated_{digest}"
    return generated_path, module_name


class MarkdownModule(pytest.Module):
    """Collect generated Python while retaining the Markdown node path."""

    def collect(self):  # type: ignore[no-untyped-def]
        try:
            source = _emit_markdown(self.path)
            self._generated_path, self._module_name = _write_generated_module(
                self.config, self.path, source
            )
        except Exception as error:
            raise pytest.Collector.CollectError(str(error)) from error
        return super().collect()

    def _getobj(self):  # type: ignore[no-untyped-def]
        import_root = str(_package_import_root(self.path))
        if import_root not in sys.path:
            sys.path.insert(0, import_root)
        spec = importlib.util.spec_from_file_location(
            self._module_name, self._generated_path
        )
        if spec is None or spec.loader is None:
            raise ImportError(f"could not load generated module {self._generated_path}")
        module = importlib.util.module_from_spec(spec)
        sys.modules[self._module_name] = module
        spec.loader.exec_module(module)
        return module
