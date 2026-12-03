# CI Pinned Downloads

This directory contains the pinned URLs and SHA-256 hashes for all external binaries
downloaded by the CI pipeline (`ci.yml`, `build.yml`, `legacy-c.yml`).

## `pins.env`

The `pins.env` file defines environment variables in the format:

```bash
VAR_NAME="URL SHA256"
```

Each entry is sourced by the CI jobs that need to download that specific binary.
The download step verifies the SHA-256 and fails the job on mismatch.

### Rules (D-43)

1. **Every external binary** used by the pipeline must have an entry here.
2. **No unpinned downloads**: URLs must be fixed versions (tags, release assets),
   never `master`, `main`, `latest`, or unversioned paths.
3. **SHA-256 is mandatory**: The hash is verified by the download script.
4. **Vendored when possible**: If a binary is small and stable (like the MinGW
   SDL2 libraries), it should be committed to `deps/windows/` instead of
   downloaded.
5. **One file only**: All pinned downloads live in this single `pins.env`.
   Do not scatter hashes across workflow files.

### Current Status

- **M-1**: Template created, no entries yet (no Rust dependencies need downloads).
- **M-2**: Will populate entries for SDL2, SDL2_mixer, SDL2_ttf, and libxmp
  MinGW libraries after verifying the Windows 7 import-table gate passes.
- **13a-1**: `rusty_enet` comes from crates.io (locked via `Cargo.lock`), no entry needed.

### Usage in CI

```yaml
- name: Download SDL2_mixer
  env:
    SDL2_MIXER_MINGW_URL: ${{ secrets.SDL2_MIXER_MINGW_URL }}
    SDL2_MIXER_MINGW_SHA256: ${{ secrets.SDL2_MIXER_MINGW_SHA256 }}
  run: |
    source ci/pins.env
    URL="${SDL2_MIXER_MINGW_URL%% *}"
    SHA="${SDL2_MIXER_MINGW_SHA256}"
    curl -fsSL "$URL" -o SDL2_mixer.tar.gz
    echo "$SHA  SDL2_mixer.tar.gz" | sha256sum -c -
    # ... extract and install ...
```

The secrets are stored in GitHub Actions repository secrets and injected into
the workflow environment. The `pins.env` file in the repository contains only
the variable names as documentation; the actual values are **not** committed.