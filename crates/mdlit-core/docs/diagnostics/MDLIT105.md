# MDLIT105: Unknown Frontmatter Field [warning]

## Rationale
The `mdlit` configuration block in YAML frontmatter supports specific options: `output`, `language`, `deny_warnings`, `diagnostic_spans`, and `extensions`.
When an unrecognized field is included in the `mdlit` mapping, mdlit emits a warning to alert you to possible typos.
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
