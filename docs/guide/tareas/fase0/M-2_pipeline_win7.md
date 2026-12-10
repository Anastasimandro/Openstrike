# M-2 — Windows 7 build pipeline (win7 target, import gate, Wine smoke, artifact)

## 1. Identification

- ID: `M-2` · Phase 0 — Foundations and Rust migration · Status: ✅ done — the board in `02_TAREAS.md` is the record of the completion
- File: `tareas/fase0/M-2_pipeline_win7.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Prove and automate the Windows 7 build: cross-compile the workspace for `x86_64-win7-windows-gnu` with `-Zbuild-std` on Linux CI, gate the produced binaries on their import tables, run the headless tests under Wine, publish the artifact, pin every external download with a SHA-256, and **decide the pinned nightly date (PD-2)**.

## 3. Context and initial state

- Windows 7 is a requirement (`D-33`). The only way to get a Windows 7 binary from a modern Rust is a Tier 3 `*-win7-windows-*` target built with `-Zbuild-std`; a newer nightly can break it, so the date is pinned.
- Windows 8/10-only APIs imported by the standard library or a crate make the binary fail to start on Windows 7 (the known offenders are listed in `05` §1).
- CI cannot run a real Windows 7. Wine proves the binary starts, not that it works on Windows 7 (the manual proof is `W7-1`).
- The legacy pipeline downloaded SDL2_mixer 2.8.0 and `libxmp.dll` without checksums (finding F-27).

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\05_REFERENCIA_LIBS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\09_DISTRIBUCION_RENDIMIENTO.md`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\legacy-c.yml`
- `C:\Users\A\Proyectos\Openstrike\deps\windows\`

## 5. Dependencies

- `M-1` ✅.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Spike: build the placeholder workspace for `x86_64-win7-windows-gnu` with `-Zbuild-std=std,panic_abort` on a few candidate nightly dates (starting with the one pinned by `M-1`); pick the **newest date for which the build and the Wine smoke test pass** and write it in `rust-toolchain.toml`.
- `.cargo/config.toml`: the `win7` alias and the `-L` paths to the vendored/pinned SDL2, SDL2_mixer and SDL2_ttf MinGW libraries (verified by a link smoke test in `M-7`).
- Script `scripts/check_win7_imports.sh`: lists the imported functions of every `.exe`/`.dll` of the package with `x86_64-w64-mingw32-objdump -p`, fails on the denylist of `05` §1, prints the list of imported DLLs, and fails if `api-ms-win-crt-*.dll` or `ucrtbase.dll` appears without a documented exception (it would need the Windows 7 Universal CRT update).
- A negative fixture: a tiny C program importing `WaitOnAddress`, built in CI, which the script must reject.
- Jobs in `ci.yml`: `win7-build` (installs `gcc-mingw-w64-x86-64-posix`, builds, runs the gate, uploads `openstrike-windows-x64` with the flat layout of `01_FLUJO_AGENTE.md` §6) and `wine-smoke` (installs Wine, runs the cross-compiled `cargo test` binaries and the game binary in `--version` mode).
- Link the GNU runtime statically (libgcc, winpthread) so that no extra DLL is needed; list the remaining DLL dependencies and justify each.
- `scripts/fetch_pins.sh` and `ci/pins.env`: SDL2 2.28.5, SDL2_mixer 2.8.0, SDL2_ttf 2.22.0 and `libxmp.dll` (URL + SHA-256); the script verifies every hash and fails on mismatch. Vendor them into `deps/windows/` only if the user authorises touching that folder; otherwise download in CI.
- `docs/WIN7.md`: how the pipeline works, how to bump the nightly, how to run `W7-1`.

## 7. Allowed files

- `C:\Users\A\Proyectos\Openstrike\rust-toolchain.toml`, `C:\Users\A\Proyectos\Openstrike\.cargo\config.toml`
- `C:\Users\A\Proyectos\Openstrike\scripts\check_win7_imports.sh`, `C:\Users\A\Proyectos\Openstrike\scripts\fetch_pins.sh`, `C:\Users\A\Proyectos\Openstrike\ci\**`
- `C:\Users\A\Proyectos\Openstrike\.github\workflows\ci.yml`
- `C:\Users\A\Proyectos\Openstrike\docs\WIN7.md`
- `C:\Users\A\Proyectos\Openstrike\crates\openstrike\Cargo.toml`, `C:\Users\A\Proyectos\Openstrike\crates\openstrike\build.rs` (only if the static-link flags need it)

## 8. Out of scope

- SDL2/GL code (`M-7`) and audio (`M-8`).
- Running on a real Windows 7 (`W7-1`).
- Dropping Windows 7 support.
- Touching `legacy-c.yml`.

## 9. Implementation plan

1. On a scratch branch, try `cargo +<date> build -Zbuild-std=std,panic_abort --target x86_64-win7-windows-gnu --release` for a handful of dates; keep a table (date → build result → Wine result).
2. Choose the date; update the toolchain file; record the table in `docs/WIN7.md`.
3. Write the import gate and its negative fixture; wire both into `win7-build`.
4. Add `wine-smoke`; make the tests run headless (no window).
5. Add the pins and the fetch script; make `win7-build` use them.
6. Run the whole pipeline; read the DLL list and decide on static linking.

## 10. Acceptance criteria

- [ ] `win7-build` and `wine-smoke` are green on `main`; the artifact `openstrike-windows-x64` has the flat layout.
- [ ] The import gate passes on the real binary and **fails** on the negative fixture (both shown in the CI log).
- [ ] No `api-ms-win-crt-*`/`ucrtbase.dll` import, or a written exception that says what Windows 7 needs.
- [ ] Every external download has a URL and a SHA-256 in `ci/pins.env`, and a wrong hash fails the job (negative test recorded).
- [ ] The chosen nightly date is in `rust-toolchain.toml`, the table of tried dates is in `docs/WIN7.md`, and PD-2 is resolved by a new decision `D-46` in `07_DECISIONES.md`.
- [ ] `docs/WIN7.md` explains how to bump the nightly safely.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- CI runs of `win7-build` and `wine-smoke`.
- The negative-fixture and wrong-hash runs.
- Open the produced `.exe` with `objdump -p` and attach the imported-DLL list.

## 12. Risks and findings

- Tier 3 can break on any nightly; the table of dates is the safety net.
- Wine is not Windows 7: do not report this task as proof that the game runs on Windows 7.
- If every candidate date fails, stop and report; the fallback (pinning an older stable toolchain for Windows) is a user decision.
- The denylist is initial; extend it in the same commit whenever a new offending import is found.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `07_DECISIONES.md`: add `D-46` (the pinned date) and remove PD-2 from the open list.
- `05_REFERENCIA_LIBS.md`: replace the "candidate" date with the decided one.

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not start `M-4`, `M-7` or `W7-1`.

