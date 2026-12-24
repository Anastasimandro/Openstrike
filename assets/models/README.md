# Player models (`14b-2`)

Original assets created for OpenStrike under the same licence as the project
(GPL-3.0-or-later). They are not copied from Quake II or any other game.

| File | Team | Format | Content |
|---|---|---|---|
| `player_ct.md2` | Counter-Terrorist | Quake II MD2 v8 | 144 vertices, 72 triangles, 12 frames |
| `player_t.md2` | Terrorist | Quake II MD2 v8 | Same geometry, own skin name |

The low-poly blocky figure is generated procedurally: head, torso, two arms and
two legs as boxes (144 vertices / 72 triangles), with the standard MD2 layout
(68-byte header, skins, texture coordinates, triangles, frames; frame scale
0.35, translation `(-24, -56, -16)`). The parser converts the MD2 axes
(+X forward, +Y left, +Z up) to the game axes (-Z forward, +X right, +Y up).

Frames and animations (frame names are the MD2 animation keys):

| Animation | Frames | FPS at 64 Hz | Loop |
|---|---|---|---|
| `idle` | `idle0`, `idle1` | 4 (16 ticks/frame) | yes |
| `run` | `run0` … `run3` | ~10.7 (6 ticks/frame) | yes |
| `shoot` | `shoot0`, `shoot1` | ~12.8 (5 ticks/frame) | yes |
| `die` | `die0` … `die3` | 8 (8 ticks/frame) | no (holds last frame) |

The renderer applies the team colour as a uniform (`CT` blue, `T` orange), so
the two model files share the same geometry and only differ in their skin name.
Normal bytes are 0–5 (valid MD2 normal indices); the renderer computes flat
face normals from the frame geometry for the simple directional shading.
