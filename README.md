# Linux preview host

Build from the sibling quartz checkout with `cargo run --offline -- demo`. The public quartz sources and the independent depth checkout must be available locally.

The runner reads a trusted plan, a gem and optional documents in that order. Use `target/proof/runner compositions/document.plan target/proof/document.gem README.md` from quartz. A session file can replace the plan and select several launches from the following parts.

The broker keeps document snapshots outside the worker. It checks each request against the shared scope. Each launch gets a fresh process with a syscall filter and a two-second alarm. The preview limits input snapshots to 6 MiB. It has no terminal sanitization or general resource accounting. Only use the provided test gems.
