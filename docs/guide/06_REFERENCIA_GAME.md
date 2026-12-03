# 06_REFERENCIA_GAME — Exact gameplay values

> **PROTECTED DOCUMENT.** English translation of the original; **no value has
> been changed** by the Rust migration. The only authorised correction remains
> the snapshot size (26 → 31, D-15). Code blocks keep the original identifiers
> (Spanish, C-style) so that the values stay diff-able against the original;
> they are language-neutral pseudo-code. Rust names are in
> `09_GLOSARIO.md` ("Legacy name map"); serialization rules in
> `04_REFERENCIA_C99.md` §10.
>
> All movement values are already implemented and verified in
> `src/physics/pmove.h/c` (legacy C; Rust port: `M-6`). Weapons/economy/
> rounds/grenades/network values are the specifications for Systems 8-14 — DO
> NOT invent other values.
>
> Open point, **not an edit of this file**: `SV_STEPSIZE` is 18 here; the
> `origin/main` C code was changed to 32 (PD-1 in `07_DECISIONES.md`). Until the
> user decides, the Rust port uses the value written in this file (18).

---

## Movement — tick at 64 Hz (IMPLEMENTED, reference pmove.c)

```
On ground: friction (SV_FRICTION over XZ, control SV_STOPSPEED) — ONLY if
           ticks_en_suelo > BHOP_GRACE_TICKS (bhop window: the first 6
           ticks after landing do not apply friction)
           → jump (edge): vel.y = JUMP_IMPULSE + immediate air-accel
             clamped to AIR_WISH_SPEED 30 + XZ cap 320
           → no jump: accelerate with wish_speed by state (250/130/85)
In air:    gravity 800 (clamp -3500) + air strafing SV_AIRACCELERATE 12 with
           wish_speed clamped to AIR_WISH_SPEED 30 (CS:GO sv_air_max_wishspeed
           — only well-measured strafing gains; W in the air gives nothing)
           + XZ cap 320 on EVERY air tick
Integrate: pos += vel * dt     → then floor collision (and walls in 5a-2)
Landing:   hit floor && pos.y <= fh.y + 0.5 && vel.y <= 0
           ( PhysPlayer.ticks_en_suelo counts ticks on ground; 0 in air )
```

### Constants (pmove.h — DO NOT change without a design decision)
```
SV_GRAVITY 800  SV_MAXVELOCITY 3500  SV_FRICTION 5.5  SV_STOPSPEED 80
SV_ACCELERATE 5.5  SV_AIRACCELERATE 12  AIR_WISH_SPEED 30
BHOP_MAX_SPEED 320  BHOP_GRACE_TICKS 6  SV_STEPSIZE 18
SPEED_RUN 250  SPEED_WALK 130  SPEED_DUCK 85  JUMP_IMPULSE 301.993012
VIEW_HEIGHT_STAND 64  VIEW_HEIGHT_DUCK 28
JUMP_CUT_VEL 120  COYOTE_TICKS 2  JUMP_BUFFER_TICKS 3
```

### Jump improvements (quality of life)
- **Variable jump height (jump cut):** if you release SPACE while rising, `vel.y` is clamped to `JUMP_CUT_VEL` (120 u/s). Allows short jumps ("tap jump") and precise height control.
- **Coyote time:** `COYOTE_TICKS` (2 ticks = ~31 ms) after leaving the ground during which you can still jump. Avoids timing failures when running over edges.
- **Jump buffer:** `JUMP_BUFFER_TICKS` (3 ticks = ~47 ms) if you press SPACE before landing → it jumps automatically on touching the ground. Improves fluency in jump chains.

### Bounding boxes (Hammer units) — for collision 5a-2/5a-3/5c
```c
Standing:  mins(-16, 0, -16)  maxs(16, 72, 16)    /* radius 16, height 72 */
Crouched:  mins(-16, 0, -16)  maxs(16, 36, 16)
/* mins.y = 0 → the player's base is at pos. maxs.y = 72 ≈ 1.90 m */
```

---

## Arsenal — System 8

```c
typedef enum {
    /* Pistols */  ARMA_GLOCK, ARMA_USP_S, ARMA_P2000, ARMA_P250,
                   ARMA_FIVE_SEVEN, ARMA_TEC9, ARMA_DEAGLE,
    /* SMGs */     ARMA_MAC10, ARMA_MP5, ARMA_MP7, ARMA_MP9,
                   ARMA_PP_BIZON, ARMA_P90, ARMA_UMP45,
    /* Rifles */   ARMA_AK47, ARMA_M4A4, ARMA_M4A1_S, ARMA_FAMAS, ARMA_GALIL,
                   ARMA_AUG, ARMA_SG553, ARMA_AWP, ARMA_SSG08, ARMA_G3SG1, ARMA_SCAR20,
    /* Shotguns */ ARMA_NOVA, ARMA_XM1014, ARMA_MAG7, ARMA_SAWEDOFF,
    /* LMGs */     ARMA_M249, ARMA_NEGEV,
    /* Special */  ARMA_CUCHILLO, ARMA_BOMBA_C4, ARMA_COUNT
} ArmaID;

typedef struct {
    const char *nombre;
    u16 precio, cadencia;       /* cadencia in RPM */
    u8  dano_cabeza, dano_cuerpo, penetracion, cargador, reserva;
    f32 velocidad_mov;          /* multiplier 1.0 = no penalty */
    TipoArma tipo;
} DatosArma;
```

### VERIFIED rows (use as-is)
| Weapon | Price | Head damage* | Body damage* | Pen. | RPM | Mag. | Reserve | Move speed |
|---|---|---|---|---|---|---|---|---|
| AK-47 | $2700 | 143 | 36 | 2 | 600 | 30 | 90 | 0.98 |
| M4A4 | $3100 | 131 | 33 | 2 | 666 | 30 | 90 | 0.98 |
| AWP | $4750 | 459 | 115 | 3 | 41 | 10 | 30 | 0.87 |
| Desert Eagle | $700 | 158 | 53 | 2 | 267 | 7 | 35 | 1.00 |
| Glock-18 | $0 (T) | 46 | 28 | 1 | 400 | 20 | 120 | 1.00 |

\* without helmet, point blank. **The remaining rows (8a) must be checked against
public CS:GO data and marked `/* TUNING */` if in doubt.**
Damage rule: head ≈ 4× body; armor multipliers and distance fall-off are
defined in 8b-2.

---

## Economy — System 10b

```c
DINERO_INICIAL 800 · DINERO_MAXIMO 16000 · BONUS_VICTORIA 3250
BONUS_KILL_ARMA 300 · BONUS_KILL_CUCHILLO 1500 · BONUS_PLANT_BOMBA 300
BONUS_DERROTA[5] = { 1400, 1900, 2400, 2900, 3400 }   /* index = streak */

/* ALWAYS clamp when giving money */
u32 nuevo = (u32)j->dinero + cantidad;
j->dinero = nuevo > DINERO_MAXIMO ? DINERO_MAXIMO : (u16)nuevo;
```

## Rounds — System 10a/10c

```c
RONDAS_PARA_GANAR 16 · CAMBIO_LADO_RONDA 16
TIEMPO_RONDA_S 115 (1:55) · FREEZE_TIME_S 7 · BUY_TIME_S 20
TIEMPO_BOMBA_S 40 · DEFUSE_SIN_KIT_S 10 · DEFUSE_CON_KIT_S 5

FASE_FREEZE → FASE_COMPRA → FASE_ACTIVA → FASE_POST → next round
/* BUY lasts the first 20 s of the round (you can buy while moving) */
Results: CT_ELIMINO, T_ELIMINO, BOMBA_EXPLOTO, BOMBA_DESACTIVADA, TIEMPO_AGOTADO
/* Bomb: plant 3 s in a bomb site (zone_es_bomb_site_a/b), C4 40 s,
   defuse keeps progress if released (CS:GO) — decide in 10c */
```

---

## Grenades — System 9

```c
Data:                duracion_s  radio_dano  dano_max
GRANADA_HE           0           350         98
GRANADA_FLASHBANG    3           500         0
GRANADA_SMOKE        18          144         0
GRANADA_MOLOTOV      7           120         40
GRANADA_INCENDIARIA  7           120         40
GRANADA_DECOY        15          0           0

/* Physics (9a) — exact pattern: */
g.vel.y -= SV_GRAVITY * 0.5f * dt;          /* half gravity */
Vec3 nueva = pos + vel*dt;
if (colision_mapa(pos, nueva, &normal)) {   /* reuse the generalised ray_triangulo */
    float dot = vec3_dot(g.vel, normal);
    g.vel = vec3_scale(vec3_sub(g.vel, vec3_scale(normal, 2.0f * dot)), 0.45f);  /* bounce 0.45 */
} else { g.pos = nueva; }
```

---

## Netcode — System 13/14

```c
/* Channel 0 reliable (round events, commands) · channel 1 unreliable (snapshots, input) */
typedef enum {
    PKT_SNAPSHOT = 0x01, PKT_INPUT = 0x02, PKT_EVENTO_RONDA = 0x03,
    PKT_CHAT = 0x04, PKT_CONEXION = 0x05, PKT_DESCONEXION = 0x06
} TipoPaquete;

/* Player snapshot — EXACTLY 31 bytes serialized (originally __attribute__((packed))
   in C; in Rust: explicit little-endian Writer/Reader), 20 Hz (50 ms) */
{ u8 id; f32 pos_x,y,z; f32 vel_x,y,z; i16 yaw, pitch; u8 hp; u8 flags; }
/* yaw/pitch ×100 as integer. flags: bit0 crouched, 1 on_ground, 2 walking, 3 shooting */

/* Client input — 17 bytes, 30 Hz (~33 ms) */
{ u32 tick; f32 wish_x, wish_z; i16 yaw, pitch; u8 flags; }
/* flags: jump, crouch, walk, shoot, reload */
```

### Prediction and reconciliation (13c-2/3)
```c
#define HISTORIAL_LEN 128                 /* 2 s at 64 Hz */
static EstadoPredecido historial[HISTORIAL_LEN];   /* { tick, pos, vel } ring buffer */

reconciliar(tick_servidor, pos_servidor):
  if (vec3_distance(pos_servidor, pos_actual) < 1.0f) return;   /* ignore micro-error */
  /* re-simulate the saved inputs from tick_servidor up to the current one */
```

### Remote interpolation (14b-1)
- Buffer of 2 snapshots per remote player; interpolate with the `alpha`
  that `renderer_draw_frame` already receives (currently discarded).
- Max. 10 players → fixed array.

---

## Network constants balance (immovable rules)
- Server tick: 64 Hz · snapshots 20 Hz · client input 30 Hz.
- NOTHING more frequent — it is the budget of the 310M and of modest connections.
