```python $header
# Header from compact syntax
```

```python { id = "imports", once = true }
import math
```

```python $main
@{header}
@{imports}

def run():
    print("compact base")
```

```python { id = "main", append = true, sep = "\n" }
    print("appended with toml")
```

```python $main+
    print("appended with compact plus")
```

```python { id = "*" }
@{main}
```
