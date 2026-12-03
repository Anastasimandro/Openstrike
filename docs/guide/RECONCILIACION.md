# RECONCILIACION — Inventory and correspondence of sheets and tasks

> Documents how many executable sheets exist, how they correspond to the 96
> sheets that were originally requested, and what changed with the Rust
> migration (version 3 of the guide). Nothing is invented to reach a number.

---

## 1. Inventory

### Original guide (v2)

```text
Completed .................................. 12   (systems 1–5, bhop)
Executable pending ......................... 56 + 1 deferred
Executable in the backlog .................. 69   (including 2b, 5c, 6a, which were already ✅)
Total units ................................ 82
Requested sheets ........................... 96
Difference ................................. 14
```

(The v2 board counted 12 completed while three of the 69 "executable" tasks —
`2b`, `5c`, `6a` — were already ✅. That inconsistency is fixed below.)

### This version (v3: Rust migration)

```text
Completed in the legacy C (historical) ..... 15   (the 12 above + 2b, 5c, 6a)
Executable (Rust track) .................... 79
Deferred to v1.1 ........................... 1    (8f)
-----------------------------------------------------
Total units ................................ 95
```

The 13 added units are the **versioning system** (`VER-01`, guide 3.1.0), the
**migration** (`M-0` … `M-10`, 11 tasks) and the **Windows 7 verification** (`W7-1`). `I-1` and `I-2` already existed and were
rewritten for Rust (they remain 2 of the 3 infrastructure tasks).

```text
Phase 0 (foundations+Rust) . 12   VER-01, M-0 … M-10
Phase 2 .................... 22   (25 of v2, minus 2b/5c/6a now legacy-completed)
Phase 3 .................... 18
Phase 4 .................... 23
Infrastructure ............. 3    I-1, I-2, W7-1
Release .................... 1    REL-01
-----------------------------------
Executable ................. 79
```

---

## 2. Why 96 requested sheets do not become 96 files

- **Systems 1–5, bhop and `2b`, `5c`, `6a`**: completed, consolidated in
  `tareas/HISTORICO_1-5.md` and in their own files (the three of phase 2 keep their
  files with a "Legacy result" section).
- **Map content (system 19)**: the requested sheets were 5 maps × 3 phases = 15.
  They are kept as 15 executable files.
- **Big systems** requested as one sheet (`13a`, `13b`, `13c`, `13d`, `14b`, `16b`,
  `7a`, `7c`, `8b`) were **split** into independent subtasks, each with its own
  file; the split keeps one session = one task.
- **Replaced or retired** items are recorded in `07_DECISIONES.md` §5 (R-xx).
- The difference of 14 between 96 and 82 is the net effect of: sheets absorbed
  into others, the split of big tasks, `8f` deferred, and requested items that the
  guide could not locate. **Missing sheets are not invented.**

---

## 3. Correspondence of IDs

| Concept | v2 | v3 |
|---|---|---|
| Versioning system | — | `VER-01` (new, guide 3.1.0) |
| Rust migration | — | `M-0` … `M-10` (new) |
| Windows 7 verification | — | `W7-1` (new) |
| Sanitizers / quality gates | `I-1` (ASan on the C build) | `I-1` (ASan + Miri + no-alloc + fuzz on Rust) |
| Local toolchain | `I-2` (MinGW/CMake) | `I-2` (rustup + MinGW, check-only scripts) |
| ENet integration | `13a-1` vendored C ENet | `13a-1` `rusty_enet` crate in `openstrike-net` |
| Network transport location | `src/net/` C | `crates/openstrike-net` |
| Dependency on completed C tasks (`3`, `4a`…`5b`, `2b`, `5c`, `6a`) | the C task | its Rust port (`02_TAREAS.md` §3) |

File names and IDs of every v2 task are unchanged.

---

## 4. What was corrected in the board

| Issue in v2 | Fix in v3 |
|---|---|
| "12 completed" vs 15 tasks marked ✅ | 15 legacy-completed, 79 executable, arithmetic shown |
| `2b` ✅ with evidence that was not in the audited checkout | status note + re-proof in `M-7` |
| `5c` ✅ with a skipped criterion | reopened inside `M-6` (the case must execute) |
| `6a` ✅ with a fatal-init bug | fixed in `M-8` |
| No task covered Windows 7 | `M-2`, `W7-1` |
| Unresolved `SV_STEPSIZE` change | `PD-1` (open decision) |
| `10c` contradicting `06` (defuse progress) | `D-42` |
| `stats.json` vs `stats.dat` | `config/stats.cfg` |

---

## 5. Integrity checks

Run on the files of this version; the results are in `MIGRACION.md` §6:

- every task file has the 15 sections;
- no duplicate IDs; every ID of the board has a file and vice versa;
- every relative link points to an existing file;
- files are UTF-8 without BOM and with LF endings;
- `06_REFERENCIA_GAME.md` hash recorded.

---

## 6. Rule for future changes

If a task is added, split or merged, update `02_TAREAS.md`,
`tareas/00_ORDEN_IMPLEMENTACION.md` and this document in the same session, and do
not renumber existing IDs.
