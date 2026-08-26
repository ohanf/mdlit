# Tests for mdlit-example

The package is installed by uv while this Markdown file remains the test source.

This package is a very powerful mathematics library, and we need to validate that the provided functions work as expected.
Naturally the first function to verify is that addition works properly:

```python $test-add
def test_add():
    assert add(2, 3) == 5
```

Of course, when testing a package, you need to import the methods that you will be testing

```python $imports
from mdlit_example import add, div
```

We imported `div`, so we should also verify the division edge case

```python $test-div
def test_div():
    with pytest.raises(ZeroDivisionError):
        div(9, 0)
```

Oh, we forgot to import `pytest` when we did our package imports, we can append to that block to keep things tidy.

```python $imports+

import pytest
```

The recursive nature of blocks and the ability to append can also be really useful for parameterized tests, generically of the form:

```python $test-params
@pytest.mark.parametrize(
    "input_pair,expected",
    @{build parameters}
)
def test_many_add(input_pair: tuple[int, int], expected: int):
    left, right = input_pair
    assert add(left, right) == expected
```

Be sure to define the inputs:

- First we want to verify the basics of addition with two positive numbers
    ```python $params
    (1, 2)
    ```
- Then, positive and negative to simulate subtraction
    ```python $params+
    ,(4, -3)
    ```
- Naturally two negatives comes next
    ```python $params+
    ,(-5, -6)
    ```
- And finally the sanity check of adding nothing to something
    ```python $params+
    ,(9, 0)
    ```

With those "inputs" we should also define our expected outputs

1. ```python $expected
   3
   ```
1. ```python $expected+
   ,1
   ```
1. ```python $expected+
   ,-11
   ```
1. ```python $expected+
   ,9
   ```

Which we can nicely compose as

```python ${build parameters}
list(zip([
    @{params}
],[
    @{expected}
]))
```

Putting it all together is nice and compact

```python $[*]
@{imports}

@{test-add}
@{test-div}

@{test-params}
```
