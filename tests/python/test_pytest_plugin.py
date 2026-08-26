"""Integration tests for the installed pytest plugin.

Run these after installing the package, for example with ``pip install .``.
"""

import textwrap

pytest_plugins = ["pytester"]


def test_markdown_collection_is_opt_in_and_keeps_fixtures(pytester):
    pytester.makeconftest(
        """
        import pytest

        @pytest.fixture
        def answer():
            return 5
        """
    )
    pytester.makepyfile(
        test_regular="""
        def test_regular():
            assert True
        """
    )
    pytester.makefile(
        ".md",
        test_markdown="""
        ```python $main
        def test_fixture(answer):
            assert answer == 5
        ```
        """,
    )

    without_plugin = pytester.runpytest("-q")
    without_plugin.assert_outcomes(passed=1)

    with_plugin = pytester.runpytest("--mdlit", "-q")
    with_plugin.assert_outcomes(passed=2)


def test_graph_errors_fail_collection_with_markdown_location(pytester):
    pytester.makefile(
        ".md",
        test_invalid="""
        ```python $main
        @{missing}
        ```
        """,
    )

    result = pytester.runpytest("--mdlit", "-q")
    result.assert_outcomes(errors=1)
    result.stdout.fnmatch_lines(["*MDLIT007*"])


def test_package_relative_imports_keep_normal_module_behavior(pytester):
    package = pytester.path / "sample_pkg"
    package.mkdir()
    (package / "__init__.py").write_text("")
    (package / "helper.py").write_text("VALUE = 7\n")
    (package / "test_relative.md").write_text(
        textwrap.dedent(
            """
            ```python $main
            from .helper import VALUE

            def test_relative_import():
                assert VALUE == 7
            ```
            """
        )
    )

    result = pytester.runpytest("--mdlit", "-q", "sample_pkg")
    result.assert_outcomes(passed=1)


def test_configured_pattern_collects_multiple_markdown_modules(pytester):
    pytester.makeini(
        """
        [pytest]
        mdlit = true
        mdlit_patterns = *_mdlit.md
        """
    )
    pytester.makefile(
        ".md",
        first_mdlit="""
        ```python $main
        def test_first_mdlit():
            assert True
        ```
        """,
        ignored="""
        ```python $main
        def test_ignored():
            raise AssertionError("this file is not configured")
        ```
        """,
    )

    result = pytester.runpytest("-q")
    result.assert_outcomes(passed=1)
