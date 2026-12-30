# Linux preview host

Build from the sibling quartz checkout with `cargo run --offline -- demo`. The public quartz sources and the independent depth checkout must be available locally.

The runner reads a trusted plan, a gem and optional documents in that order. Use `target/proof/runner compositions/document.plan target/proof/document.gem README.md` from quartz. A session file can replace the plan and select several launches from the following parts.

Use `runner --publish FILE SESSION PART ...` to grant an explicit host destination for sealed replacements. The broker replaces FILE on successful publication. Choose a trusted directory. The default session is memory-only. See the sibling quartz launch guide for the save demo and limits.

For a shared chert tree image use `runner --volume IMAGE SESSION PART ...` with a `directory disk` session. From the quartz checkout, `cargo run --offline -- fs --linux ls projects.img` runs the folder guest against an existing image. The broker locks the image and handles block I/O. Close any VM using it first. Keep backups outside the image.

The broker keeps document snapshots outside the worker. It checks each request against the shared scope. Each launch gets a fresh process with a syscall filter and a two-second alarm. The preview limits input snapshots to 6 MiB. It has no terminal sanitization or general resource accounting. Only use the provided test gems.

Run `cargo run --offline -- count README.md` from quartz to compare the same cat and wc binaries on both hosts. Each guest has a separate broker thread and worker process. Only the producer receives the document. The brokers share a 4 KiB stream for the lifetime of the row.

## Try a folder gem

After building the demo in quartz, create a new directory called `Applications/Example.gem` in a scratch location. Copy `target/proof/document.gem` into it as a regular file called `main`. The example below assumes the scratch location is the quartz checkout.

```text
target/proof/runner gem list Applications
target/proof/runner gem run compositions/document.plan Applications/Example.gem README.md
target/proof/runner gem watch Applications
```

Move Example.gem out of Applications with your file manager. The foreground watcher prints a fresh list within about a second. A blank line ends each list. Stop it with Ctrl+C. The next list command reads the directory again even if the watcher was stopped during the move. Run the same command with the new path to launch the portable copy.

Discovery lists candidate folders, including incomplete ones. It skips dot names, symlinks and ordinary files. Launch opens the directory and its regular main file without following either final symlink. Use trusted parent directories and a trusted plan outside the gem. Ordinary launch accepts local edits. There is no installed background service.

## Rebuild a signed export

Use `runner gem rebuild DIR PUBLISHER/APP --trust POLICY [--output FILE]` with a trusted Rust source bundle. The standalone runner compares the resulting executable byte for byte against the signed copy. It needs the matching host Rust toolchain with the x86_64-unknown-none target and GNU objcopy. Compilation requires Bubblewrap, GNU timeout and permission to create Linux user and network namespaces.

To install directly from a signed source repository in `src`, use `runner gem install-from Applications Book.gem src local/stable quartz/document --trust src.trust`. The installer builds locally, checks the executable against the signed digest and attaches the repository. Use `runner gem sync Applications Book.gem src --trust src.trust` for later updates. The repository and quartz checkout can both be absent.

## Repository maintenance

Use `runner gem audit ROOT --trust POLICY` to check a signed catalog and every release. Renew with `runner gem publish ROOT repo ID GENERATION KEY --trust POLICY`, substituting `source` for `repo` on source repositories. Increase the generation at each renewal. Catalogs expire after seven days by default. Keep the writable policy directory when clearing the cache.

Use `runner gem rotate POLICY PUBLISHER/APP FIRST_SERIAL PUBLIC_KEY` to authorize a replacement Ed25519 key from a given release serial. [The operator guide](../quartz/docs/reference/gems.md#publish-a-local-catalog) covers offline expiry and revocation.

Run `runner gem promote ROOT STORE --trust POLICY` to publish an audited snapshot to a local depot store. Serve it with `depot STORE`. The signing tools remain on the publisher's machine.

## Complete releases and repositories

The [gem guide](../quartz/docs/reference/gems.md) in the sibling checkout covers source, assets and offline documentation. Use `runner gem manifest DIR PUBLISHER APP VERSION SERIAL` to inventory a fresh release. Sign the manifest and catalog with separate keys as described in the guide. Verification uses `/usr/bin/ssh-keygen` and a caller-controlled policy directory. Use `runner gem install ROOT NAME.gem VERSION DIR --trust POLICY`, `runner gem attach ROOT NAME.gem REPO CHANNEL --trust POLICY`, then `runner gem sync ROOT NAME.gem REPO --trust POLICY`. Launch with `runner gem run-verified PLAN ROOT/NAME.gem PUBLISHER/APP POLICY` to check the exact release used. Detach offline with `runner gem detach ROOT NAME.gem`. For HTTPS, replace `REPO` with the base URL. Use `--mirror URL --cache DIR` before `--trust POLICY` to fetch from a second location and cache artifacts. Use `--offline DIR` instead of `--cache DIR` to reuse the same repository snapshot without contacting either server. Remote downloads require `/usr/bin/curl`.

## Managed folders on Linux

From the quartz checkout, choose an existing writable Applications directory and a new gem name.

```text
target/proof/runner gem install Applications Demo.gem 1 target/proof/document.gem
target/proof/runner gem update Applications Demo.gem 2 target/proof/join.gem
target/proof/runner gem run compositions/join.plan Applications/Demo.gem README.md Cargo.toml
target/proof/runner gem rollback Applications Demo.gem
target/proof/runner gem run compositions/document.plan Applications/Demo.gem README.md
```

Install publishes by renaming a hidden staging directory on the same filesystem. Update and rollback replace the plain text file `current` inside the gem. Its first line names the active release and its optional second line names the rollback release. Existing releases stay on disk, including local changes. Interrupted staging may leave unselected files. Inspect them before cleanup. Keep the application root trusted and avoid simultaneous manual edits. These commands use local test executables only.
