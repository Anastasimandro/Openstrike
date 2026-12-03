# 00_INDICE_SISTEMAS — Systems map

> Each system has a functional reference document. Concrete values are in
> `06_REFERENCIA_GAME.md`; the real code is in `03_CODIGO_MAP.md`; the network
> is in `../multiplayer/`.

---

## 1. Systems and documents

The numbers are those of the project's original system numbering (the same
ones the task IDs use). The `sistemas/` folder groups several systems per
document; systems 13, 14 and 19 have their own location, shown at the end.

| Systems | Document | Main tasks |
|---|---|---|
| 1. Base, window and loop | `00_CONTEXTO.md` / `03_CODIGO_MAP.md` | Legacy ✅ → `M-9` |
| 2. Render and resources | `sistemas/01_RENDER_Y_RECURSOS.md` | `M-7`, 12a, 20 |
| 3. Physics and collisions · 5. Movement and bhop | `sistemas/02_FISICA_Y_COLISIONES.md` | `M-5`, `M-6`, 8b-1, 14b-2 |
| 4. Map format, zones and waypoints | `sistemas/03_MAPA_ZONAS_WAYPOINTS.md` | `M-4`, 19-* |
| 6. Audio | `sistemas/04_AUDIO.md` | `M-8`, 6b |
| 8. Weapons · 9. Grenades | `sistemas/05_ARMAS_GRANADAS.md` | 8a–8e, 9a, 9b |
| 10. Rounds, economy and C4 | `sistemas/06_RONDAS_ECONOMIA_C4.md` | 10a, 10b, 10c |
| 7. HUD · 11. Settings · 12. Menus | `sistemas/07_HUD_MENUS_AJUSTES.md` | 7a–7c, 11, 12a–12c |
| 15. Spectator · 16. Bots · 17. Radio · 18. Stats | `sistemas/08_BOTS_ESPECTADOR_RADIO_STATS.md` | 15, 16a–16c, 17, 18 |
| 20. Distribution and performance | `sistemas/09_DISTRIBUCION_RENDIMIENTO.md` | 20, REL-01, `W7-1` |

- **Systems 13 and 14 (network):** `multiplayer/` (01–05).
- **System 19 (content of the five maps):** `sistemas/03_MAPA_ZONAS_WAYPOINTS.md`
  for the format and the `19-<map>-*` tasks for the content.
- **Rust migration (phase 0):** `tareas/fase0/` (`M-0` … `M-10`).

## 2. Functional dependencies

```text
Base (1) → Render (2) → Maps (4 and 19)
Base (1) → Physics (3) → Movement (5) → Weapons (8) → Grenades (9) → Rounds (10)
HUD (7) ← Physics (3), Weapons (8), Rounds (10)
Audio (6) ← Physics (3), Weapons (8)
Bots (16) ← Maps (4 and 19), Physics (3), Weapons (8), Rounds (10)
Multiplayer (13/14) ← Physics (3), Weapons (8), Rounds (10), HUD (7)
Distribution (20) ← everything
Everything ← Rust migration (M-0 … M-9)
```

## 3. Ownership rule

- A system documents the **behaviour and decisions of its area**.
- It does not redefine values of `06`.
- It does not duplicate the network architecture; it links to `../multiplayer/`.
- It does not replace the code map; it links to `03_CODIGO_MAP.md`.
- If a change affects two systems, the task must say which is the normative
  source and which one just consumes it.

## 4. States

- **Implemented:** exists in the repo and CI covers it.
- **Parcial:** a base exists but the task scope is missing.
- **Pending:** does not exist yet.
- **Future:** outside v1; recorded in `07_DECISIONES.md`.

The real per-task state is in `02_TAREAS.md`. **Note:** until the Rust port is
done, "Implemented" means "implemented in the frozen C reference"; the system is
not available in the Rust build until its `M-*` task is ✅.
