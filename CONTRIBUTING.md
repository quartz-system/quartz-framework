# Contributing to the Quartz framework

Follow the [Quartz engineering constitution](https://github.com/quartz-system/quartz/blob/main/CONSTITUTION.md).
Keep it simple. When adding code, look for something the change lets us
remove. Explain any net growth. Preserve readable code, tests and diagnostics.
Keep legacy behavior in isolated, directly tested adapters.

Run `cargo run --offline -- budget` from the sibling Quartz checkout.
CI reports growth and warns above 50,000 nonblank lines per repository. Line count alone never blocks a merge.
The workflow checks the public counter against pinned digests. Review the Rust
changes before updating those digests with `sha256sum quartz/tools/budget/{ci,count}.rs`
from the parent directory.
Changes to accounting and workflows require explicit maintainer review.

## Where changes belong

Trace a launch from the broker to the worker. The broker opens the requested
resources, prepares the session and handles requests. The worker receives its
bindings and executable over a socket. Keep host paths in the broker.

| Responsibility | Source |
| --- | --- |
| Session setup, scheduling and host dispatch | [main.rs](main.rs) |
| Worker bootstrap, confinement and calls | [worker.rs](worker.rs) |
| Linux file checks and atomic publication | [files.rs](files.rs) |
| Application directories and packed gems | [gem.rs](gem.rs) and [archive.rs](archive.rs) |
| Chert images and profile backups | [volume.rs](volume.rs) and [profile.rs](profile.rs) |
| Window, input, sound and display device | [media.rs](media.rs) and [gpu.rs](gpu.rs) |

Quartz supplies composition, scope checks and repository policy. Change
those shared rules once in Quartz and test both hosts. Keep Linux mechanisms
here. Introduce a platform interface only when a second provider needs it.

Run the following commands in order from the workspace containing both
checkouts. They share a proof directory and require the native test setup.

```sh
(cd quartz && cargo test --offline)
(cd quartz && cargo run --offline -- demo)
(cd quartz && cargo run --offline -- archive)
(cd quartz && cargo run --offline -- repository)
quartz-framework/installer/build
quartz-framework/installer/test
```
