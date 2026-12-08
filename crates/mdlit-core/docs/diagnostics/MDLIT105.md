# MDLIT105: Unknown Frontmatter Field [warning]

## Rationale
The `mdlit` configuration block in YAML frontmatter supports `output`, `language`, `deny_warnings`, `diagnostic_spans`, `extensions`, and `rust`. The `rust` mapping supports `module_name` and `visibility` for the Rust build helper. Unrecognized fields in `mdlit` or `mdlit.rust` trigger this warning.
External top-level keys outside the `mdlit` block (such as `title` or `author`) are standard document metadata and are ignored without warnings.

## Erroneous Markdown Example

---
title: My Document
mdlit:
  output: dist/app.py
  priority: 10
---

```python $main
print("hello")
```

## Remediation
Check the spelling of the fields under the `mdlit` block in your YAML frontmatter.
Remove unrecognized configuration keys or move document-level metadata outside the `mdlit` namespace.
