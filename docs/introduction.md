---
title: "Introduction"
description: "Track who performed an action and which resources it affected."
weight: 1
---

Laravel Audit Logs Rust records structured audit events from [Laravel Rust](https://laravel.com/rust). Record an event when a domain action succeeds. For example, a document service can record who published a document, which tenant owns it, and which revision went live. The audit history keeps the actor and target identities as they were when the event occurred.

[Install the package](installation), [record an event](basic-usage/recording-events), and [query the audit history](advanced-usage/querying-logs).
