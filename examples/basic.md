# Basic mdlit example

This paragraph is rendered normally by Markdown clients.

```python $imports
from operator import add
```

```python $main
@{imports}

print(add(2, 3))
```

The following block is an implicit output section:

```python $run
@{main}
```

This ordinary code fence is documentation only:

```python
print("shown in Markdown, not emitted")
```
