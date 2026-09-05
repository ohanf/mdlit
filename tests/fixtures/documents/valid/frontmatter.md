---
title: Frontmatter Demo
description: A document with embedded mdlit frontmatter
author: mdlit team
mdlit:
  output: tests/fixtures/expected/frontmatter.py
  language: python
  deny_warnings: true
  extensions:
    custom_lang: .custom
---

# Main Section

```python $main
print("frontmatter")
```
