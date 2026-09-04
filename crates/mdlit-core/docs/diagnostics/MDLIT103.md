# MDLIT103: Unknown Metadata Field [warning]

## Rationale
Inline TOML block headers accept standard recognized fields: `id` (string), `append` (boolean), `once` (boolean), and `sep` (string).
Unrecognized keys trigger a warning to catch typos and forward-compatibility discrepancies early.

## Erroneous Markdown Example

```python { id = "worker", priority = 10 }
def worker():
    pass
```

## Remediation
Verify the spelling of metadata keys in `{ ... }`.
Supported keys are `id`, `append`, `once`, and `sep`.
