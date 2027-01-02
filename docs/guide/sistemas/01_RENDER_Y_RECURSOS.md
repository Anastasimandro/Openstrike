# 01_RENDER_Y_RECURSOS — Render, shaders, textures and assets

> System 2. Real code: `crates/openstrike/src/renderer/` and `main.rs`
> (legacy: `src/renderer/`, `src/main.c`). Hardware values in `00_CONTEXTO.md`;
> code map in `03_CODIGO_MAP.md`.

---

## 1. Current state

- OpenGL 2.1 with GLSL 1.20.
- One static VBO for the map geometry.
- One shader `world.vert` / `world.frag`: diffuse × vertex-baked lightmap.
- **Real textures:** max 64 materials, RGBA, `GL_NEAREST`, wrap `REPEAT`,
  vertical flip, checkerboard 64×64 fallback at index 0. PNG decoded with the
  `image` crate in Rust (legacy C used `stb_image`).
- No VAOs, no UBOs, no normal maps, no TBN.
- `draw_frame(alpha)` draws the map in **material batches**; `alpha` is not used yet.
- **Draw calls = number of distinct materials in the map.** The earlier version of
  this guide said both "1" and "9" in different places; the truth depends on the
  commit: the audited checkout drew the test room with **1** (every face used the
  texture `checker`), `origin/main` drew it with up to **9** once the 9 PNGs
  were present. The budget is ≤ 10 for the test room and 150 for any map.
- **Measured in the Rust port (`M-7`, repo `0.0.11`):** the map is reordered by
  material at load time, so the test room is **9 batches / 9 `glDrawArrays`**
  for 9 PNGs + the fallback (the legacy per-run switching needed 11 because the
  two boxes split their `box_side` faces). The `gl-smoke` CI job asserts ≤ 10
  and records the counter, the non-background pixels and the zero-allocation
  steady state.

The current renderer is a base, not the final visual target. The map tasks
(`19-*`) produce the content with real textures.

> **Status of the Rust port:** done in `M-7` (repo `0.0.11`). The behaviour below
> is what `crates/openstrike/src/renderer/` implements and what the `gl-smoke`
> CI job re-proves on every push.

---

## 2. Hard constraints

- GL 2.1: no `GenVertexArrays`, `texture()`, `in/out`, UBOs or
  `layout(location=...)`.
- GLSL 1.20: `attribute`, `varying`, `texture2D()`, `gl_FragColor`.
- Textures ≤ 512×512; `GL_NEAREST` filter; no costly mipmaps unless measured.
- At most 150 draw calls per frame.
- No heap allocation in the game loop; asset loading happens at start.
- Target VRAM: 512 MB. Do not load giant atlases or duplicate textures.
- Windows (7+) and Linux must build from the same code.
- All GL calls are `unsafe` and live only in `platform/gl.rs` (`04` §3).

---

## 3. Map pipeline

```text
map::load (serde_json) → Map { vertices, faces, texture[64] }
           → Renderer::load_map() → builds batches per material
           → Textures::load_map() → loads GL textures (image crate)
           → static VBO
           → Renderer::draw_frame() → loop: Textures::bind() + DrawArrays per batch
```

- `MapVertex` is the exact VBO layout: position 3f, UV 2f, light 3f, stride 32
  (`#[repr(C)]`, compile-time `size_of`/`offset_of!` asserts).
- If a field is added, update at once: struct, stride, `offset_of!`, shader
  attributes and the JSON loader.
- `MapFace.texture` → `Textures::index_by_name()` → material index → GL texture.
- **Material batches:** consecutive faces with the same texture merge into one
  `DrawArrays`.
- CCW winding seen from the inside; an inverted face breaks floor collision.
- The map lives in a `Box<Map>` allocated once, never on the stack.

---

## 4. Real textures (task `2b` legacy ✅; Rust port in `M-7`)

Verified design:

1. `Textures::new()` right after the GL context → fallback checkerboard 64×64 (index 0).
2. `Textures::load_map(map, "assets/textures/")`: two passes — register the unique
   names of `MapFace.texture` + try to load `<name>.png` with the `image` crate.
3. RGBA conversion, vertical flip, `GL_NEAREST`, wrap `REPEAT`.
4. **Maximum 64 materials** (`MAX_MATERIALS`). Reject with a warning if > 512×512.
5. Draw loop: `Textures::bind(idx)` + `DrawArrays`.
6. **Batched drawing**: `load_map` groups consecutive faces by material;
   `draw_frame` iterates the batches.
7. Visible fallback (checkerboard) if the material is missing or fails to load — **never crashes**.

Verification recorded for the legacy build (CI run #44595612549, on
`origin/main`): 9 distinct textures in the test room (floor, ceiling, 4 walls,
box_top, box_side, ramp), 9 draw calls (≤ 10 target), textures ≤ 256×256, no
leaks, fallback proven by deleting a texture, relative paths OK on Linux and
Windows. **The Rust port must re-prove each point** (`M-7` acceptance
criteria) because the guide previously recorded them for code that is not in
the audited checkout.

Future (outside v1): texture atlases, compression, mipmaps, anisotropic
filtering only if measurements on the 310M allow it (V-12).

---

## 5. Lighting

- Current light is vertex-baked per face (`MapVertex.light`).
- No dynamic lights or real-time shadows.
- The shader multiplies diffuse × per-vertex light.
- Any improvement (per-texel lightmap, shadows, fog) must measure its cost and
  respect GL 2.1.
- No normal maps or TBN in v1.

---

## 6. Sky, fog and details

- Sky: can be a textured quad/box or a background colour; not a priority for the
  first playable version.
- Fog: useful to hide the end of the map and reduce overdraw; decided by
  measurement.
- Decals (impacts): fixed array and limited budget; future if performance allows.
- Muzzle flash and weapon effects: solved in the HUD/effects render, with fixed
  arrays and no per-frame allocation.

---

### First-person weapons

- `renderer/viewmodel` (repo `0.0.72`): own models (`D-26`) generated in code at
  load from side profiles and tubes, in one static buffer shared by all weapons.
- Hands (repo `0.0.80`, replaces the surface nets of `0.0.73`): one closed cage
  of quads per hand (`handcage.rs`), rounded by one Catmull-Clark step at load;
  the game draws the cage laid onto that shape, about 2,000 triangles a hand. A
  painted atlas (`handpaint.rs`) gives glove, seams, skin and nails. Finger, palm
  and thumb sizes are measured on the reference (`handdims.rs`); weapon widths and
  heights too (`weapondims.rs`). Only measurements: no mesh or texture of the
  reference. Five hand meshes serve every weapon.
- Finger skinning (repo `0.0.74`, `anim.rs`): each hand has a root and three
  bones per digit; vertices blend two of them in the vertex shader. Poses are
  one curl angle per digit, so a frame sends 16 matrices per hand.
- One inline GLSL 1.20 program (per-pixel light) and one 256x256 detail texture
  generated at load (`texture.rs`): mottling, scratches, wood grain, pores.
  Depth is cleared before drawing so the weapon never sinks into walls.
- A few draw calls (one per moving piece), plus one 2D batch for the muzzle
  flash and tracer; under 20 000 triangles per weapon with its hands; one vertex
  buffer of about 15 MB; no file, no per-frame allocation. Not yet measured on
  the 310M.
- Since repo `0.0.75` (`pack.rs`): 20-byte vertices and 16-bit indices in
  vertex-cache order, about 2.5 MB in all; drawn with `glDrawElements`. Test
  budget: under 60 000 vertices for the arms and any weapon.
- Look and framing follow CS:S as a visual reference only; every model is our
  own and nothing from the original game is in the repo (`D-26`).

- Since repo `0.0.76`: rounded bevels, a sky reflection on metal and, per
  weapon, one 512×256 single-channel side map painted at load from its own
  shapes (`paintmap.rs`): contact shadows, seams, lit edges, grooves, ports,
  screws and serrations. About 4 MB of video memory for all weapons.

- Since repo `0.0.78`: bare hands — skin from the fingertips to a turned cuff,
  shaded knuckles, jacket sleeve over the forearm — and the landing dip: a
  jump's touchdown drops the viewmodel, noses it down and springs it back.

### Fields of view (repo `0.0.75`)

- Both are player settings (Video tab), in degrees across a 4:3 screen as in
  CS; wider screens see more to the sides.
- `fov` (game): 70..=110, default 90 (73.74° vertical).
- `weapon_fov` (viewmodel lens, independent): 54..=68, default 54.
- A test projects the arms at 54 and 68 on 5:4, 4:3, 16:9 and 21:9 through
  draw, idle, reload and shot: the cut end of an arm must never be visible.

---

## 7. Player models

- Task `14b-2` (repo `0.0.66`) adds the own MD2 loader in
  `C:\Users\A\Proyectos\Openstrike\crates\openstrike-core\src\md2.rs` and the
  renderer in `C:\Users\A\Proyectos\Openstrike\crates\openstrike\src\renderer\md2.rs`.
- The parser is safe code with bounds-checked reads and caps (`MD2_MAX_VERTICES`
  512, `MD2_MAX_TRIANGLES` 1024, `MD2_MAX_FRAMES` 128, `MD2_MAX_TEXCOORDS`
  1024); a malformed file returns `Md2Error`, never a panic. Frame scale must be
  finite and positive; MD2 axes (+X forward, +Y left, +Z up) map to the game axes
  (-Z forward, +X right, +Y up).
- Two generated original-GPLv3 team models live in
  `C:\Users\A\Proyectos\Openstrike\assets\models\player_{ct,t}.md2` (144
  vertices, 72 triangles, 12 frames: `idle0..1`, `run0..3`, `shoot0..1`,
  `die0..3`). Origin and licence are recorded in `assets/models/README.md`.
- Animation selection is `select_animation(speed, shooting, hp)`: dead (`hp == 0`)
  → `die`, shooting → `shoot`, speed > 20 u/s → `run`, else `idle`. Frames run at
  64 Hz ticks (16/6/5/8 per frame); `die` plays once and holds the last frame.
  Frame blending happens on the CPU between the two frames of the tick.
- Drawing uses one inline GLSL 1.20 program (`u_proj`, `u_view`, `u_model`,
  `u_color`), one dynamic float buffer and one draw call per model with its own
  matrix; there are no VAOs, no UBOs and no textures. Flat face normals are
  computed at load time and shaded with a single directional light.
- Budgets: at most 10 instances per frame (the ten player slots), 3 072 expanded
  vertices and 18 432 floats (72 KiB) of scratch/dynamic buffer; both loaded
  models stay below the 1 MiB `MD2_MEMORY_BUDGET_BYTES` limit (measured in
  `gl_smoke`). Ten models cost ten draw calls and zero allocations over steady
  frames.
- A missing or corrupt model never crashes: `is_placeholder(team)` is true and
  the remote players of that team draw the `13e-1` world-space placeholder in
  one 2D batch (`MD2_DEAD_COLOR` when `hp == 0`).
- The client loop wiring of `main.rs` (`Md2Instance` from `RemotePlayer` poses)
  is outside §7 of `14b-2`; remote players still use `13e-1` placeholders in the
  live loop until a later session wires the renderer.

---

## 8. Tests and performance

- Build on CI Linux and Windows.
- Verify that the game starts and draws the map on both.
- Measure FPS, draw calls and VRAM on the 310M (V-12).
- If a texture or a model is added, check the budget is not exceeded.
- A renderer change must include a screenshot or visual description in the task
  report.
- Pure parts (batch building, `Textures` name→index table, fallback selection)
  are unit-tested in `C:\Users\A\Proyectos\Openstrike\crates\openstrike` without a GL context.

---

## 9. Typical mistakes

| Mistake | Cause | Fix |
|---|---|---|
| A GL call crashes/returns null | `gl::load_with` was not called or ran before the context | call it once, right after `gl_create_context` |
| Shader does not compile | GLSL 1.30+ syntax | use attribute/varying/texture2D |
| Invisible faces | inverted winding | check CCW from the inside |
| Black texture | wrong UV or path | check `MapFace.texture` and the PNG decode error |
| FPS drop | too many textures/draw calls | group by material and measure |
| Texture upside down | missing vertical flip | `flipv()` before upload |

---

## 10. Related documents

- `03_CODIGO_MAP.md` — renderer, shader and map sections.
- `05_REFERENCIA_LIBS.md` — OpenGL 2.1 and the `image` crate.
- `tareas/fase0/M-7_plataforma_renderer.md` — Rust port.
- `tareas/fase2/2b_texturas.md` — legacy textures task.
- `tareas/fase3/14b-2_modelos_md2.md` — player models.
