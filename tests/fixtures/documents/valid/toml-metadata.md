```python { id = "imports", once = true }
from operator import add
```

```python { id = "main" }
@{imports}

def calculate():
    return add(1, 2)
```

```python { id = "main", append = true, sep = "\n\n" }
if __name__ == "__main__":
    print(calculate())
```

```python { id = "*" }
@{main}
```
