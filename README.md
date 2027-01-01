# Linux preview host

[Linux preview downloads](https://quartz-os.org/#download) · [Contributing](CONTRIBUTING.md)

On x86-64 Linux, download `quartz-install` and run these commands as your normal user.

```sh
chmod +x quartz-install
./quartz-install install
./quartz-install check
export PATH="$HOME/.local/bin:$PATH"
quartz-gem install xonotic
xonotic
```

## Linux preview 7 development build

The installer includes the public release key and the signed inventory for the original Xonotic download. Install GnuPG with gpgv and coreutils for the generic build. Existing owners of that exact file can run `quartz-gem attach xonotic` offline. New installs attach automatically.

```sh
quartz-gem status xonotic
quartz-gem sync xonotic
quartz-gem rollback xonotic
quartz-gem unpin xonotic
quartz-gem detach xonotic
```

Bare `sync` still refreshes desktop entries. Only a named sync requests an upgrade. Use `--system` immediately after the operation for the shared installation. The watcher forgets the subscription when it sees the canonical file disappear. Keep profiles separate.

Sync checks the signed release serial, file inventory, full download and executable imports. It compares the previous inventory, local contents and incoming release. Keep local maps under `mods/` where both releases permit additions. The manager preserves those bytes. Game support for loading those maps is separate. The embedded `assets/base.tree` counts as one file.

Conflicts stop the update. Repeat with `--keep PATH`, `--take PATH` or `--save PATH` for each conflict. Save writes a numbered local copy in the working directory and takes upstream. Verify and initial attachment require clean releases. Rollback checks both copies and pins the restored version. Keep a backup before editing. File and receipt publication are separate renames. Reserve room for the download, merged file and previous version.

Set `QUARTZ_DEPOT` to an absolute directory or HTTPS mirror for a personal installation. The mirror supplies `Xonotic.gem` and `Xonotic.inventory.gpg`. The preview uses a single release key and increasing serials per attachment. It does not guarantee that a mirror serves the latest version. Run `installer/check-inventory` for isolated upgrade tests.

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

The two executables in the sibling `quartz/target/proof` directory embed the runner, GPU helper, display launcher and folder gem. Choose `quartz-install install` for a terminal or launch `quartz-setup` for the standalone Enamel dialog under X11 or XWayland. The CLI executable has no X11 link dependency. Use `quartz-install check` to compare installed files with the embedded copies.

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

## Scoped UDP

Declare `udp datagram 1 duplex optional` in the application imports. The
trusted launcher can grant a single peer with a plan line such as
`udp udp 192.0.2.42:26000`. The first word names the binding. Omitting
the line keeps POSIX UDP private to the process. Each grant is scoped to
its worker and uses a connected, nonblocking IPv4 or IPv6 socket on the Linux host.

Each write sends one datagram and each read consumes one reply. The maximum
payload is 4096 bytes. An empty queue returns WOULD_BLOCK. MATCH_PEER takes
four IPv4 or sixteen IPv6 octets followed by a big-endian port. It checks the existing grant
without changing it. Sealing releases the socket. The POSIX adapter reserves
the role `udp` for one outbound socket per address family. Other applications can
use the bound interface directly. Hosting, multicast and broadcast are
outside this interface.

For multiple peers, the trusted plan can use `udp udp-list` with
`QUARTZ_UDP_PEERS` set to a space-separated list of numeric IPv4:port or [IPv6]:port pairs
in the broker environment. Without both, the list grants nothing.
MATCH_PEER returns 1 for a list match and 0 for a single peer. A negative
result denies the destination. List reads and writes include a six-byte
IPv4 and port prefix in network byte order. IPv6 uses four zero bytes,
the sixteen address bytes and a two-byte port. The broker checks every write
and accepts replies only from peers contacted on that socket. The list is
fixed at launch. Discovery policy belongs to the launcher.

### Resizable OpenGL windows

With the Linux host OpenGL provider the plan selects an initial window size.
The broker passes the X11 window ID directly to the EGL helper. Compatible
drivers swap the window buffers without a per-frame CPU transfer. The
software presentation fallback uses a pbuffer and an X11 image. Force
that path with `QUARTZ_GL_COPY=1`. Both keep the context across resizes. Input event 5 carries the new drawable width and height
in `dx` and `dy`. Use those dimensions for the next viewport and projection.
The provider reserves a sparse 256 MiB frame region for up to 8192 × 8192 RGBA
pixels. Native QEMU and fixed-size software displays keep their original limits.

## Linux session controls

Alt+Enter requests fullscreen from the X11 window manager. The resulting
resize event sets the drawable size.

A trusted launcher can set `QUARTZ_IMPORT_HELPER` to an absolute executable
path for a mounted session. Opening `assets/import/NAME` invokes the helper
with one leaf name. It must enforce its own allowlist and write approved
bytes to stdout. The runner caches the first four distinct results, including
failures, for the session. Each call can block for 30 seconds and return up
to 64 MiB. Leave the variable unset to disable imports.

## Linux preview 6

Use the [installer guide](https://quartz-os.org/guide.html#linux) for Fedora, Debian, Arch or the generic per-user installer. The CLI is named `quartz-gem`. The user watcher links `gem` if that name is available.

- Run `quartz-gem install xonotic`, then `xonotic`. Use `quartz-gem shortcut xonotic` for a desktop link. Run a separate copy with `quartz-gem run ./Xonotic.gem`.
- A system package also supports `sudo /usr/bin/quartz-gem install --system xonotic`. Personal copies take priority. Game settings belong to the player.
- The systemd path units watch `~/Applications` and, for shared installations, `/opt/quartz/Applications`. Each application declares its command inside the gem. Move it out to unregister it. Move it back to restore the command and menu. The optional desktop link can be requested again. Only register applications you trust. Desktop metadata does not authenticate a publisher.
- Run `quartz-gem sync` to refresh manually or `quartz-gem watch` in a session without systemd. A package installation may require a new login to activate the user path unit.
- `quartz-gem uninstall xonotic` deletes the personal game file. `sudo /usr/bin/quartz-gem uninstall --system xonotic` deletes the shared one. Uninstalling the framework preserves games and profiles. Run `quartz-gem unlink` before removing a system package to clear your own launchers.

After building the runner dependencies, use `installer/build`, then `installer/packages` with rpmbuild, dpkg-deb, bsdtar and zstd installed. Test with `installer/test` and `installer/check-packages`.

### Linux release checks

Build on Debian 12 or supply its libc at link time on a newer x86-64 machine.
The library stays on the builder. The package script checks versioned glibc
symbols in the installer, CLI, runner and graphics helper against 2.36.

```sh
mkdir -p ../quartz/target/preview7/lib
id=$(podman create docker.io/library/debian:bookworm)
podman cp "$id:/usr/lib/x86_64-linux-gnu/libc.so.6" ../quartz/target/preview7/lib/libc.so
podman rm "$id"
QUARTZ_LIBC=$(realpath ../quartz/target/preview7/lib) installer/build
installer/test
installer/packages
installer/check-packages
```

Place the matching preview-source.tar.gz in the release directory, then use
`installer/sign FINGERPRINT` with a dedicated GnuPG home and rpmsign.
Run `installer/check-clean fedora`, `installer/check-clean debian` and
`installer/check-clean arch` in turn. Each uses a disposable Podman image,
installs the package and dependencies, runs the document gem, removes the
package and tests a per-user install. Desktop sessions require separate tests.

### Desktop gems

To make a console gem, create a directory with a compiled Quartz image named
`main` and a UTF-8 file named `desktop`. Put the command on the first line
and the display name on the second. For example,

```text
quartz-reader
Quartz Reader
```

An ID starts with a lowercase ASCII letter and uses lowercase letters, digits
and hyphens. Limit it to 64 bytes. The title can use up to 128 bytes. Add an
optional `icon.png` at the root (up to 512 KiB and 1024 pixels per side).
Keep the Chert index within 16 KiB. The desktop reader checks the executable
and reads these entries without unpacking the asset tree.

From the workspace root, build the sample used in the desktop checks.

```sh
mkdir -p demo
cp quartz/target/proof/document.gem demo/main
printf 'quartz-reader\nQuartz Reader\n' > demo/desktop
cp website/store/apps/xonotic/icon.png demo/icon.png
quartz/target/proof/runner gem pack demo Renamed.gem
quartz-gem info Renamed.gem
quartz-gem thumbnail Renamed.gem extracted.png
```

The output path for a thumbnail must be new. Double-click a trusted gem to
open it or move it to ~/Applications for a menu entry and command. A generic
launch supplies console output only. The test reader has no document grant.
Applications needing other resources still need a suitable launch composition.
The existing Xonotic release uses a legacy adapter and bundled artwork.
File recognition alone never grants the game profile to another application.

The system packages install one MIME type and handler at package installation.
The user watcher manages installed commands, menu entries and shortcuts.
If upgrading from preview 4 or 5 run `quartz-gem sync` once to remove old
per-user overrides, or log in again. The generic installer needs shared-mime-info,
desktop-file-utils and xdg-user-dirs. On systems without a user systemd
session start `quartz-gem watch` at login.

Full MIME lookup distinguishes Chert and Ruby tar files by content. Filename-only
views can be ambiguous. Shell and menu icons are separate from file previews.
GNOME can sandbox the system thumbnailer but cannot run one in a private home.
Dolphin file previews depend on the KDE preview backend and size settings.

With the system package installed, run `installer/check-desktop kde /path/to/Renamed.gem`
or `installer/check-desktop gnome /path/to/Renamed.gem` from this repository.
The checks use KDE 6 service tools or GIO and the GnomeDesktop 3.0 introspection
bindings in a fresh home.
