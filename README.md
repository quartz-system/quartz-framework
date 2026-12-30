# Linux preview host

[Contributing](CONTRIBUTING.md)

Build from the sibling quartz checkout with `cargo run --offline -- demo`. The public quartz sources and the independent depth checkout must be available locally.

The runner reads a trusted plan, a gem and optional documents in that order. Use `target/proof/runner compositions/document.plan target/proof/document.gem README.md` from quartz. A session file can replace the plan and select several launches from the following parts.

Use `runner --publish FILE SESSION PART ...` to grant an explicit host destination for sealed replacements. The broker replaces FILE on successful publication. Choose a trusted directory. The default session is memory-only. See the sibling quartz launch guide for the save demo and limits.

For a shared chert tree image use `runner --volume IMAGE SESSION PART ...` with a `directory disk` session. From the quartz checkout, `cargo run --offline -- fs --linux ls projects.img` runs the folder guest against an existing image. The broker locks the image and handles block I/O. Close any VM using it first. Keep backups outside the image.

The broker keeps document snapshots outside the worker. It checks each request against the shared scope. Each launch gets a fresh process with a syscall filter and a two-second timeout by default. The preview limits aggregate input snapshots to 768 MiB. It has no terminal sanitization or general resource accounting. Only use the provided test gems.

Run `cargo run --offline -- count README.md` from quartz to compare the same cat and wc binaries on both hosts. One broker polls the worker processes. Only the producer receives the document. The two guests communicate through a 4 KiB stream for the lifetime of the row.

## Profiles and mounted assets

Use `runner profile init saves.img baseoa` to create a private writable volume. Export with `runner profile export saves.img copy.profile` and restore into a fresh image with `runner profile import copy.profile new.img`. Export verifies all live data on new large volumes. If a payload sector fails, try `runner profile recover saves.img previous.profile` to export the preceding revision. Recovery is best effort. Backups include all application files. Keep them private. See the [profile walkthrough](../quartz/docs/reference/profiles.md#try-a-profile).

For large read-only trees, `runner --volume saves.img --mount SESSION APP.gem PLAN base.tree` lets the caller bind a mounted directory. Reads are served from the open gem on demand. The launch budget applies to snapshots. See [on-demand assets](../quartz/docs/reference/launch.md#on-demand-assets) for the trusted plan and session syntax.

## Single-file gems

A packed gem and a development directory use the same launch path. To read
one bundled document, run `runner gem run PLAN APP.gem --asset=NAME`.
The name is relative to the gem's assets. Empty names and path components
such as `..` are rejected. Pass a host document as a separate launch choice.

The preview can read selected entries from a large archive on demand.
Repository operations that read the whole gem through the Linux directory
adapter still have a 16 MiB limit. A successful direct launch of a large gem
doesn't establish that it can be updated through a repository.

Use `cargo run --offline -- archive` from quartz for the cross-host proof. Follow the [single-file walkthrough](../quartz/docs/reference/gems.md#try-a-single-file-gem) to pack, inspect, run and unpack an application. The CLI provides temporary desktop access while direct file manager support remains pending.

## Subscribe to a signed gem

After installing or copying the signed gem into Applications, you can choose a channel.

```sh
runner gem attach Applications Book.gem repo stable --trust repo.trust
runner gem sync Applications Book.gem repo --trust repo.trust
runner gem detach Applications Book.gem
```

Attach checks the exact installed release. Detach works offline. Copying the gem leaves its local subscription behind. A changed file cannot receive updates under the old subscription.

## Try a legacy folder gem

After building the demo in quartz, create a new directory called `Applications/Example.gem` in a scratch location. Copy `target/proof/document.gem` into it as a regular file called `main`. The example below assumes the scratch location is the quartz checkout.

```text
target/proof/runner gem list Applications
target/proof/runner gem run compositions/document.plan Applications/Example.gem README.md
target/proof/runner gem watch Applications
```

Move Example.gem out of Applications with your file manager. The foreground watcher prints a fresh list within about a second. A blank line ends each list. Stop it with Ctrl+C. The next list command reads the directory again even if the watcher was stopped during the move. Run the same command with the new path to launch the portable copy.

Discovery lists candidate archives and legacy folders. It skips hidden names and symlinks. Launch opens the directory and its regular main file without following either final symlink. Use trusted parent directories and a trusted plan outside the gem. Ordinary launch accepts local edits. There is no installed background service.

## Rebuild a signed export

Use `runner gem rebuild DIR PUBLISHER/APP --trust POLICY [--output FILE]` with a trusted Rust source bundle. The standalone runner compares the resulting executable byte for byte against the signed copy. It needs the matching host Rust toolchain with the x86_64-unknown-none target and GNU objcopy. Compilation requires Bubblewrap, GNU timeout and permission to create Linux user and network namespaces.

To install directly from a signed source repository in `src`, use `runner gem install-from Applications Book.gem src local/stable quartz/document --trust src.trust`. The installer builds locally, checks the executable against the signed digest and attaches the repository. Use `runner gem sync Applications Book.gem src --trust src.trust` for later updates. The repository and quartz checkout can both be absent.

## Repository maintenance

Use `runner gem audit ROOT --trust POLICY` to check a signed catalog and every release. Renew with `runner gem publish ROOT repo ID GENERATION KEY --trust POLICY`, substituting `source` for `repo` on source repositories. Increase the generation at each renewal. Catalogs expire after seven days by default. Keep the writable policy directory when clearing the cache.

Use `runner gem rotate POLICY PUBLISHER/APP FIRST_SERIAL PUBLIC_KEY` to authorize a replacement Ed25519 key from a given release serial. [The operator guide](../quartz/docs/reference/gems.md#publish-a-local-catalog) covers offline expiry and revocation.

Run `runner gem promote ROOT STORE --trust POLICY` to publish an audited snapshot to a local depot store. Serve it with `depot STORE`. The signing tools remain on the publisher's machine.

## Complete releases and repositories

The [gem guide](../quartz/docs/reference/gems.md) in the sibling checkout covers source, assets and offline documentation. Use `runner gem manifest DIR PUBLISHER APP VERSION SERIAL` to inventory a fresh release. Sign the manifest and catalog with separate keys as described in the guide. Verification uses `/usr/bin/ssh-keygen` and a caller-controlled policy directory. Use `runner gem install ROOT NAME.gem FILE --trust POLICY`, `runner gem attach ROOT NAME.gem REPO CHANNEL --trust POLICY`, then `runner gem sync ROOT NAME.gem REPO --trust POLICY`. Launch with `runner gem run-verified PLAN ROOT/NAME.gem PUBLISHER/APP POLICY` to check the exact release used. Detach offline with `runner gem detach ROOT NAME.gem`. For HTTPS, replace `REPO` with the base URL. Use `--mirror URL --cache DIR` before `--trust POLICY` to fetch from a second location and cache artifacts. Use `--offline DIR` instead of `--cache DIR` to reuse the same repository snapshot without contacting either server. Remote downloads require `/usr/bin/curl`.

## Legacy managed folders on Linux

From the quartz checkout, choose an existing writable Applications directory and a new gem name.

```text
target/proof/runner gem install Applications Demo.gem 1 target/proof/document.gem
target/proof/runner gem update Applications Demo.gem 2 target/proof/join.gem
target/proof/runner gem run compositions/join.plan Applications/Demo.gem README.md Cargo.toml
target/proof/runner gem rollback Applications Demo.gem
target/proof/runner gem run compositions/document.plan Applications/Demo.gem README.md
```

Install publishes by renaming a hidden staging directory on the same filesystem. Update and rollback replace the plain text file `current` inside the gem. Its first line names the active release and its optional second line names the rollback release. Existing releases stay on disk, including local changes. Interrupted staging may leave unselected files. Inspect them before cleanup. Keep the application root trusted and avoid simultaneous manual edits. These commands use local test executables only.

## Media preview

After building the demo from quartz, run `target/proof/runner target/proof/media.plan target/proof/media.gem` from that checkout. A small window opens for about 1.2 seconds and plays a stereo test tone. Arrow keys and mouse move the crosshair. Escape closes it.

The broker loads libX11.so.6 and libpulse-simple.so.0 on demand. Use a 24-bit X11 or XWayland display and a PulseAudio-compatible server. The worker gets scoped handles. The broker owns the host connections and queues up to four pending audio blocks. CLI-only launches need neither library.

For continuous rendering use `target/proof/runner target/proof/interactive.plan target/proof/media.gem`. Press C in the focused window to capture or release the mouse. Escape exits. The plan selects 640 × 480. The broker renews a two-second watchdog on complete frames for this launch. Ordinary launches get one interval without renewal. Reading 256 KiB raises the current interval to ten seconds once.

### Optional GPU display

In a development checkout, run `quartz-framework/with-gpu 1280x720 COMMAND ...` with a matching `screen video 1280x720 gpu` plan. The wrapper starts a private display helper and sets `QUARTZ_DISPLAY_QUEUE` for the broker. Normal pixel sessions need no GL libraries.

The helper uses EGL and desktop OpenGL on Linux. Native quartz uses Depth’s VirtIO GPU driver with VirGL or software scanout. Only the Linux launcher requires this helper for acceleration. The 16 MiB shared region holds a control page and command batches in its first half and the completed XRGB frame in its second half. One producer owns a display. The application never receives the device mapping.

The client transforms vertices. The GPU handles rasterization, texture sampling, blending, stencil and depth. The preview copies the result back for presentation. The helper snapshots color before display gamma or packed depth and stencil for `glReadPixels`. The client clips primitives against enabled user planes before submission. Use this experimental helper with trusted programs only.

## Host portability

Quartz applications target the same interfaces on each supported host. Host adapters translate resource handles, launch workers and enforce grants. Linux is the first implementation. Windows is a future target. Keep POSIX optional and host details such as file descriptors, process filters and window handles private to the adapter.

## Install the Linux x86-64 preview

Run `cargo run --offline -- demo` in the sibling quartz checkout first. From this checkout run `installer/build` with stable Rust and the X11 development library installed. Run `installer/test` to exercise a temporary home.

The two executables in the sibling `quartz/target/proof` directory embed the runner and GPU helper. Choose `quartz-install install` for a terminal or launch `quartz-setup` for the standalone Enamel dialog under X11 or XWayland. The CLI executable has no X11 link dependency. Use `quartz-install check` to compare installed files with the embedded copies.

Setup installs under `~/.local/lib/quartz` and refuses an existing destination. It leaves profiles, gems and shell startup files alone. Use `~/.local/lib/quartz/runner` directly. Updating, desktop registration and system-wide setup are pending.

## Experimental host OpenGL

Run `QUARTZ_HOST_GL=1 ./with-gpu 640x480 ...` for a trusted test gem that
requests the provider after opening a GPU display. Match the resolution
to the launch plan. The helper owns the EGL context. The broker checks the
display binding and negotiates QGL1 through the existing mailbox. One
helper serves one display session. Use a fresh helper for each launch.

The shared call list lives in `../quartz/userspace/graphics/scalars.rs`.
The two Rust builds use it for both sides of the wire. Keep operations
that affect client memory out of the scalar list. Validate byte counts
and offsets in `opengl.rs` before invoking the driver. The Linux prototype
requests GL 4.5 core for bounded texture and uniform reads. Buffer calls
use bound object offsets. Map and unmap transfer temporary guest copies.
Uploads are capped at 64 MiB and pixel transfers support row alignment
with default row length and no skips. Uploads and
queries are synchronous. This experimental path has no conformance or
performance guarantee. See the Xonotic recipe for the GPU tests.
