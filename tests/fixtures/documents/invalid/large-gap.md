# Algorithm Overview

This document describes an iterative algorithm with detailed mathematical explanations.

```python $compute
def compute(x):
    return x * 2
```

Here is a lengthy mathematical explanation of the computational model.

Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod
tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim
veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea
commodo consequat.

Duis aute irure dolor in reprehenderit in voluptate velit esse cillum
dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non
proident, sunt in culpa qui officia deserunt mollit anim id est laborum.

## Numerical Stability Considerations

Further notes on numerical stability and edge cases:
- Case 1: zero inputs
- Case 2: negative floating point values
- Case 3: overflow behavior
- Case 4: underflow behavior

More discussion on architectural tradeoffs and why this function is
critical to the pipeline.

```text
Some ascii diagram illustrating data flow:
  Input --> Validation --> Transformation --> Output
```

Now we provide an auxiliary routine, but inadvertently reuse the same
block ID that was declared at the top of the document:

```python $compute
def compute(x):
    return x + 2
```

```python $main
print(compute(10))
```
