---
title: "Redacting Sensitive Data"
description: "Exclude sensitive keys or replace their values before recording an audit event."
weight: 3
---

Configure the keys to remove or mask in your application environment. Both lists are empty by default.

```dotenv
AUDIT_LOG_REDACTION_EXCLUDE=password,token
AUDIT_LOG_REDACTION_MASK=email,phone
AUDIT_LOG_REDACTION_REPLACEMENT="[REDACTED]"
```

With these settings, recording an event removes `password` and `token` from the event metadata, the actor metadata, and the metadata of every target. An existing `email` or `phone` key keeps its name and receives the replacement string. The default replacement is `[REDACTED]`.

Keys match exactly and case-sensitively. A rule for `password` leaves `Password` untouched. Exclusion takes precedence when a key appears in both lists. Missing keys stay absent.

The same rules apply to top-level attribute names in [recorded changes](../basic-usage/recording-changes#redact-changes). To protect a secret inside a nested object or array, exclude or mask the entire attribute. Keep secrets out of identity names, IDs, types, and event descriptions, which are stored as supplied.

Redaction changes only the stored event, never the values you passed in. Changing the rules affects only future writes.
