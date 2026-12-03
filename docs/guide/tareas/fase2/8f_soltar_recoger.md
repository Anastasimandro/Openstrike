# 8f — Drop and pick up weapons

## 1. Identification

- ID: `8f` · Deferred (v1.1) · Status: ⏸ deferred to v1.1 (not executable in v1)
- File: `tareas/fase2/8f_soltar_recoger.md`
- Board: `02_TAREAS.md`
- Single session: this task and no other.

## 2. Objective

Allow dropping the active weapon to the ground and picking it up, with a weapon entity in the world, its associated ammo and network synchronisation.

## 3. Context and initial state

- `8d` leaves the inventory and weapon switching in v1. `8f` was removed from v1 so as not to widen the scope; it is kept as an improvement. There are no weapon entities in the world.

## 4. Mandatory references

- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\AGENTS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\01_FLUJO_AGENTE.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\04_REFERENCIA_C99.md` (Rust rules)
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\sistemas\05_ARMAS_GRANADAS.md`
- `C:\Users\A\Proyectos\openstrikeguia v2\PLAN_MAESTRO_ECC\07_DECISIONES.md`

## 5. Dependencies

- None.
- If a dependency is not complete: stop and document. Do not replace it with a provisional implementation.

## 6. Scope

- Drop the active weapon with a key.
- A world weapon entity with position, weapon and ammo.
- Pick up with `use` if there is a free slot.
- A fixed limit of weapons on the ground.
- HUD hint "Pick up X".
- On the network the host validates dropping/picking up.

## 7. Allowed files

- To be defined when v1.1 is opened; nothing is created in v1.

## 8. Out of scope

- All of v1.
- Physics of dropped weapons beyond falling to the floor.
- 3D models of weapons on the ground (v1.1 may use a placeholder).
- Buying/selling weapons.

## 9. Implementation plan

1. Not planned for v1. When v1.1 is opened, the user authorises this task and its dependencies are re-checked.

## 10. Acceptance criteria

- [ ] The weapon is dropped and appears on the ground.
- [ ] It is picked up if there is a slot and the ammo is kept.
- [ ] The weapon is not duplicated.
- [ ] The ground-weapon limit is respected.
- [ ] On the network, host and clients agree.
- [ ] Common Rust gates: `cargo fmt --check` and `cargo clippy -D warnings` clean; tests green on Linux and Windows CI; the Windows 7 build job green (import gate included); no `unsafe` in `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core`; the `no_alloc` test still passes.

## 11. Tests

- To be defined with the v1.1 authorisation.

## 12. Risks and findings

- It may enable duplication exploits if it is not validated on the host.
- It adds network state and tests; that is why it is out of v1.
- It is not implemented "on the way" during `8d`.

## 13. Documentation to update

- `02_TAREAS.md`: status and result.
- `VERSION`, `CHANGELOG.md` and `GUIDE_VERSION` of the repository: bookkeeping of `10_VERSIONES.md` §4 (a documentation-only session bumps the guide `VERSION` and its `CHANGELOG.md` instead).
- `03_CODIGO_MAP.md`: Part B file status table, signatures and constants.
- `07_DECISIONES.md` (`D-27`).

## 14. Session report

Add a "Result" section at the end of this file with: commit, CI run, files, tests, findings and `BUILD: <path>` when applicable. Use the template of `01_FLUJO_AGENTE.md` §7.

## 15. Definition of done

Scope implemented, criteria verified one by one, tests recorded, documentation updated, report written and **stop**. Do not execute in v1.

