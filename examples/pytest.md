# Pytest from Markdown

This file remains ordinary Markdown on GitHub and in VS Code. The named blocks are
materialized only by `mdlit`.

```python $helpers
def add(left, right):
    return left + right
```

```python $tests
@{helpers}

def test_add():
    assert add(2, 3) == 5

```

The extension contributes another normal pytest test to the same logical block.

```python $tests+
def test_zero():
    assert add(0, 0) == 0
```

```python $[*]
@{tests}
```
