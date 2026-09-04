# Document With Multiple Errors

This document demonstrates multiple errors reported across a single file.

```python $worker
def do_work():
    return "first worker"
```

```rust $rust_helper
pub fn helper() {}
```

```python $main
# Issue 1: Missing reference to undefined block
@{missing_task}

# Issue 2: Cross-language reference (targets rust block)
@{rust_helper}
```

```python $worker
# Issue 3: Duplicate block ID re-declaration
def do_work():
    return "second worker"
```
