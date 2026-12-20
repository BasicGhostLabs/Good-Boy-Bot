# NeonConnect

Signed, patching, self-healing updates for desktop and server apps (Windows and Linux; macOS later).

- **Side-by-side versions.** An update unpacks beside the running version and takes over by changing one small
  file. Nothing is overwritten while it runs, and shortcuts never break.
- **Rolls back by itself.** A new version is on trial until it calls `mark_healthy()`. If it crashes or never gets
  there, the starter opens the last good version and that version is never offered again.
- **Signed end to end.** An offline root key vouches for release keys; a release key signs each release list; each
  list names every file's size and SHA-256. Lists carry a sequence number and an expiry, so old lists can't be
  replayed and apps can't be frozen on an old version.
- **Small downloads.** Files are zstd-compressed and new versions arrive as patches from the copy already on disk.
  Unchanged files are copied, not downloaded.
- **Publisher control.** Gradual rollouts (by a random install id), and withdrawing a version sends installs on it
  back to their last good version.

## Parts

| Part | What it is |
| --- | --- |
| `crates/neonconnect` | The library an app links in (blocking API; run it on a worker thread). |
| `crates/starter` | The tiny program every shortcut opens. Starts the current version, watches a trial, rolls back. |
| `crates/release` | `neonconnect-release`: makes keys, signs key lists, builds patches, signs and checks release lists. |

## Install folder

```
<install folder>/
  <App>.exe            the starter, under the name shortcuts already use
  neonconnect.json     current version, last good versions, trial, skipped versions, last seen sequence numbers
  versions/<version>/  one folder per kept version (current, and the one a roll back would open)
```

An app installed the old way (one program file) moves to this layout by itself on its first successful check: the
program is copied into `versions/<its version>/` and the starter, downloaded from the signed list, takes its name.

## Server layout

Static files; any storage that serves them works. Addresses inside lists are relative to the list's folder.

```
<base>/keys.json              key list, signed by a root key
<base>/<channel>.json         release list, signed by a release key
<base>/blobs/<sha256>.zst     a whole file, compressed
<base>/blobs/<from>-<to>.patch  a patch from one copy of a file to another
<base>/report (POST)          optional: automatic roll backs are reported here
```

Apps send `x-install-id` (random, per install) so a server can split gradual rollouts fairly between two signed lists.

## Using it in an app

```rust
use neonconnect::{Check, Config, Updater};

let cfg = Config::new("myapp", "https://example.com/v1/updates/myapp/", env!("CARGO_PKG_VERSION"), "myapp.exe")
    .root_keys(option_env!("NEONCONNECT_ROOT_KEYS").unwrap_or(""));
if let Some(up) = Updater::new(cfg) {            // None in developer builds (no keys built in)
    // ...once the app really works:
    up.mark_healthy()?;
    if let Some(rb) = up.take_rollback_notice() { /* tell the person, once */ }
    // ...every 30 minutes, on a worker thread:
    match up.check()? {
        Check::Update(r) => {
            let staged = up.download(&r, |done, total| { /* progress */ })?;
            // ...at a quiet moment the app chooses:
            up.apply(&staged)?;
            std::process::exit(up.restart_code()?);
        }
        Check::GoBack { .. } => { up.roll_back("withdrawn")?; std::process::exit(up.restart_code()?); }
        Check::UpToDate => {}
    }
}
```

## Services that can't write their own folder

A locked-down service (for example a systemd unit with `ProtectSystem=strict`) can't record its own trial. Run the
updates from a separate job instead, as root, with `NEONCONNECT_SUPERVISOR=1` so the starter opens the current version
once without counting it as a start. That job checks, downloads and applies, restarts the service, watches it from
outside, then calls `Updater::confirm_current()` if it stayed up or `Updater::roll_back()` and restarts it again if not.
Good Boy's Linux server (`goodboy update`, run by `goodboy-update.timer`) is the example.

## Publishing

```sh
neonconnect-release keygen root.pem                 # once, offline; keep root.pem off every server
neonconnect-release keygen release.pem              # the release key goes into the build's secrets
neonconnect-release keys --root root.pem --key <release public> --out site/
neonconnect-release publish --app myapp --channel stable --version 1.2.0 --platform windows-x86_64 \
    --dir build/ --entry myapp.exe --starter neonconnect-starter.exe --starter-name MyApp.exe \
    --from previous-build/ --notes notes.md --out site/          # NEONCONNECT_RELEASE_KEY or --release-key
neonconnect-release verify --roots <root public> --app myapp --channel stable --out site/
neonconnect-release withdraw --app myapp --channel stable --version 1.1.0 --out site/
neonconnect-release refresh --app myapp --channel stable --out site/   # monthly, so lists never expire
```

Build apps with `NEONCONNECT_ROOT_KEYS=<root public key>` in the environment; builds without it never update.

## Tests

`cargo test --workspace --features neonconnect/make` runs the unit tests and an end-to-end test with real programs
and a local server: an old install moves over, updates, a crashing update rolls back by itself, a tampered file and
a forged key list are refused, and a withdrawn version sends the install back.

Copyright (c) 2026 Basic Ghost Labs. All rights reserved.
