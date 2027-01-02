// Copyright (c) 2026 OpenStrike Project
// viewmodel.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! First-person weapon, muzzle flash and tracer.
//!
//! The weapons and hands are own models (`D-26`) built once at load from
//! [`models`] and [`hands`], lit per pixel by one small GLSL 1.20 program.
//! Everything lives in one static buffer; a frame costs a handful of draw
//! calls, no texture, no model file and no allocation.

// Screen coordinates are far below 2^24, and no FMA (`04_REFERENCIA_C99.md` §6).
#![allow(clippy::cast_precision_loss, clippy::suboptimal_flops)]
#![allow(clippy::missing_const_for_fn)]
// Keyframe times read best with one letter.
#![allow(clippy::many_single_char_names)]

pub mod anim;
pub mod handcage;
pub mod handdims;
pub mod handpaint;
pub mod hands;
pub mod mesh;
pub mod models;
pub mod pack;
pub mod paintmap;
pub mod texture;
pub mod weapondims;

use openstrike_core::math::{cos_deg, sin_deg};
use openstrike_core::settings::{MAX_WEAPON_FOV, MIN_WEAPON_FOV};
use openstrike_core::weapons::{weapon_data, WeaponCategory, WeaponId};

use crate::platform::gl::{self, Component};
use crate::renderer::draw2d::Quad;
use crate::renderer::{focal, perspective_4_3, Renderer};
use anim::{Pose, Skeleton, BONES, IDENTITY};
use hands::Hand;
use mesh::Mesh;
use pack::{Packed, Range, POSITION_STEPS, STRIDE};

/// Ticks the muzzle flash lasts.
const FLASH_TICKS: u8 = 3;
/// Ticks the tracer takes to leave.
const TRACER_TICKS: u8 = 5;
/// Ticks of the knife swing and of the recoil recovery.
const KICK_TICKS: u8 = 9;
/// Ticks the viewmodel stays down after the player lands from a jump.
const LAND_TICKS: u8 = 20;
/// Where the reference games hold the weapon: the whole view shifted right and
/// down, in clip units of a 4:3 screen. Wider screens keep the same distance
/// in pixels per screen height.
const LENS_SHIFT: [f32; 2] = [0.20, -0.06];

const VERTEX_SOURCE: &str = "#version 120
uniform mat4 u_proj;
uniform mat4 u_model;
uniform mat4 u_bones[16];
attribute vec3 a_pos;
attribute vec3 a_normal;
attribute vec4 a_paint;
attribute vec4 a_skin;
varying vec2 v_uv;
uniform float u_step;
varying vec3 v_normal;
varying vec3 v_local;
varying vec3 v_face;
varying vec3 v_eye;
varying vec4 v_paint;
void main() {
    float first = mod(a_skin.x, 16.0);
    float second = floor(a_skin.x / 16.0);
    float weight = a_skin.y / 255.0;
    mat4 skin = u_bones[int(first + 0.5)] * weight
        + u_bones[int(second + 0.5)] * (1.0 - weight);
    vec3 position = a_pos * u_step;
    vec4 eye = u_model * (skin * vec4(position, 1.0));
    v_eye = eye.xyz;
    v_local = position;
    v_face = a_normal;
    vec3 bent = mat3(skin[0].xyz, skin[1].xyz, skin[2].xyz) * a_normal;
    v_normal = mat3(u_model[0].xyz, u_model[1].xyz, u_model[2].xyz) * bent;
    v_paint = vec4(a_paint.rgb, a_paint.a * 4.0);
    v_uv = a_skin.zw / 256.0;
    gl_Position = u_proj * eye;
}
";

// Warm sun from the upper left, cool sky, and one small detail texture: worn
// metal, grained wood, suede and skin.
const FRAGMENT_SOURCE: &str = "#version 120
uniform sampler2D u_detail;
uniform sampler2D u_paint;
uniform float u_painted;
uniform float u_hand;
varying vec2 v_uv;
varying vec3 v_normal;
varying vec3 v_local;
varying vec3 v_face;
varying vec3 v_eye;
varying vec4 v_paint;
void main() {
    vec3 n = normalize(v_normal);
    vec3 v = normalize(-v_eye);
    vec3 key = normalize(vec3(-0.45, 0.8, 0.45));
    float kind = v_paint.a;
    vec3 base = v_paint.rgb;
    vec3 f = abs(v_face);
    vec2 uv = f.x > max(f.y, f.z) ? v_local.zy : (f.y > f.z ? v_local.zx : v_local.xy);
    vec4 d = texture2D(u_detail, uv * 0.21);
    float gloss = 0.05;
    float power = 10.0;
    if (kind < 0.5) {
        base *= 0.62 + 0.76 * d.r;
        base += d.g * 0.07;
        // Finish chipped to bare steel in ragged, scattered patches.
        vec4 patch = texture2D(u_detail, uv * 0.13 + 0.37);
        float chip = smoothstep(0.64, 0.72, patch.r) * smoothstep(0.50, 0.70, d.a)
            * step(v_paint.b, v_paint.r * 1.5);
        base = mix(base, vec3(0.24, 0.24, 0.23), chip * 0.4);
        gloss = 0.16 + 0.4 * d.r;
        power = 34.0;
    } else if (kind < 1.5) {
        // Tight dark grain and open pores under a worn varnish.
        float grain = texture2D(u_detail, uv * vec2(0.19, 0.62)).b;
        float fleck = texture2D(u_detail, uv * vec2(0.45, 1.3)).a;
        base *= (0.48 + 0.95 * grain) * (0.82 + 0.36 * d.r) * (0.72 + 0.56 * fleck);
        gloss = 0.22;
        power = 22.0;
    } else if (kind < 2.25) {
        base *= (0.7 + 0.6 * d.r) * (0.78 + 0.44 * d.a);
        base += d.g * 0.09;
        gloss = 0.2;
        power = 12.0;
    } else if (kind < 2.75) {
        vec4 wide = texture2D(u_detail, uv * 0.09);
        base *= 0.86 + 0.28 * wide.r;
        base *= vec3(1.0, 0.95 + 0.1 * d.r, 0.95 + 0.1 * d.r) * (0.93 + 0.14 * d.a);
        gloss = 0.1;
        power = 14.0;
    } else if (kind < 3.5) {
        base *= 0.85 + 0.3 * d.a;
        gloss = 0.14;
    }
    // The hands wear their own painted atlas, bound where guns keep their map.
    if (u_hand > 0.5) {
        vec4 t = texture2D(u_paint, v_uv);
        base = t.rgb * v_paint.rgb;
        gloss = t.a * 0.6;
        power = 16.0;
    }
    // The painted side of the weapon: shadows, seams, lit edges and cuts.
    float side = u_painted * clamp((f.x - 0.35) * 2.5, 0.0, 1.0);
    vec2 map = (vec2(-v_local.z, v_local.y) - vec2(-8.0, -7.0)) / vec2(24.0, 12.0);
    float painted = mix(1.0, texture2D(u_paint, clamp(map, 0.0, 1.0)).r * 1.992, side);
    base *= painted;
    gloss *= painted;
    float facing = dot(n, key);
    float diffuse = max(facing, 0.0);
    vec3 sky = mix(vec3(0.36, 0.30, 0.25), vec3(0.50, 0.54, 0.62), n.y * 0.5 + 0.5);
    vec3 color = base * (sky + vec3(1.05, 0.93, 0.76) * diffuse * 0.9);
    if (kind > 2.25 && kind < 2.75) {
        color += base * vec3(0.24, 0.06, 0.02) * (1.0 - diffuse);
    }
    vec3 h = normalize(key + v);
    color += vec3(1.0, 0.93, 0.82) * pow(max(dot(n, h), 0.0), power) * gloss * 0.6;
    if (kind < 0.5) {
        // Metal mirrors a bright sky over a dim ground, split at the horizon.
        float up = reflect(-v, n).y;
        float sheen = smoothstep(-0.05, 0.55, up) * 0.07 + smoothstep(0.5, 0.95, up) * 0.07;
        color += vec3(0.78, 0.8, 0.85) * sheen * gloss;
    }
    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    color += (kind < 0.5 ? vec3(0.11, 0.115, 0.13) : base * 0.4) * rim;
    // A multiplied highlight vanishes on black, so the lit edges also add.
    color += vec3(0.55, 0.57, 0.6) * max(painted - 1.12, 0.0) * 0.22;
    if (kind > 3.5) { color = v_paint.rgb; }
    gl_FragColor = vec4(color, 1.0);
}
";

/// Gun, magazine, free hand, bolt, casing and trigger hand.
const PIECES: usize = 6;

/// One weapon already in video memory.
#[derive(Debug)]
struct Loaded {
    weapon: WeaponId,
    trigger: Hand,
    free: Option<Hand>,
    /// Each piece in the shared buffers.
    pieces: [Range; PIECES],
    rig: Rig,
    /// Its painted side, on the second texture unit.
    paint: u32,
}

/// The points of a model the animations move around.
#[derive(Clone, Copy, Debug)]
struct Rig {
    anchor: [f32; 3],
    muzzle: [f32; 3],
    support: [f32; 3],
    grip: [f32; 3],
    well: [f32; 3],
    handle: [f32; 3],
}

impl Rig {
    const fn of(model: &models::Model) -> Self {
        Self {
            anchor: model.anchor,
            muzzle: model.muzzle,
            support: model.support,
            grip: model.grip,
            well: model.well,
            handle: model.handle,
        }
    }
}

/// The program and the static buffer of every model.
#[derive(Debug)]
struct Gpu {
    program: u32,
    projection: i32,
    model: i32,
    bones: i32,
    attributes: [i32; 4],
    buffer: u32,
    indices: u32,
    detail: u32,
    /// The painted atlas of the hands.
    atlas: u32,
    hand: i32,
    painted: i32,
    skeletons: [Skeleton; Hand::ALL.len()],
    loaded: Vec<Loaded>,
}

impl Gpu {
    fn new() -> Result<Self, gl::GlError> {
        let program = gl::program_from_sources(VERTEX_SOURCE, FRAGMENT_SOURCE)?;
        let mut packed = Packed::default();
        // A test holds every mesh inside the range of the indices; one that
        // were not would be left out rather than drawn wrong.
        let mut add = |mesh: &Mesh| packed.add(mesh).unwrap_or_default();
        // The hands once, for every weapon to share.
        let mut skeletons = [Skeleton::default(); Hand::ALL.len()];
        let hands = Hand::ALL.map(|hand| {
            let (mesh, skeleton) = hands::build(hand);
            skeletons[hand.index()] = skeleton;
            add(&mesh)
        });
        let casing = add(&models::casing());
        let mut loaded = Vec::with_capacity(WeaponId::COUNT);
        for weapon in WeaponId::ALL {
            let model = models::build(weapon);
            let parts = &model.parts;
            let pieces = [
                add(&parts.gun),
                add(&parts.mag),
                model
                    .free
                    .map_or_else(Range::default, |hand| hands[hand.index()]),
                add(&parts.bolt),
                casing,
                hands[model.trigger.index()],
            ];
            // Load time, not a frame.
            #[allow(clippy::disallowed_methods)]
            let (stencils, marks) = [&parts.gun, &parts.mag, &parts.bolt].iter().fold(
                (Vec::new(), Vec::new()),
                |(mut stencils, mut marks), mesh| {
                    stencils.extend_from_slice(&mesh.stencils);
                    marks.extend_from_slice(&mesh.marks);
                    (stencils, marks)
                },
            );
            let paint = gl::create_luminance_texture(
                u32::try_from(paintmap::WIDTH).unwrap_or(0),
                u32::try_from(paintmap::HEIGHT).unwrap_or(0),
                &paintmap::paint(&stencils, &marks),
            )?;
            #[allow(clippy::disallowed_methods)]
            loaded.push(Loaded {
                paint,
                weapon,
                trigger: model.trigger,
                free: model.free,
                pieces,
                rig: Rig::of(&model),
            });
        }
        let buffer = gl::create_byte_buffer(&packed.vertices)?;
        let indices = gl::create_index_buffer(&packed.indices)?;
        let detail = gl::create_smooth_texture(texture::SIZE, texture::SIZE, &texture::detail())?;
        let atlas =
            gl::create_smooth_texture(handpaint::SIZE, handpaint::SIZE, &handpaint::atlas())?;
        gl::use_program(program);
        gl::set_int(gl::uniform_location(program, c"u_detail"), 0);
        gl::set_int(gl::uniform_location(program, c"u_paint"), 1);
        gl::set_float(
            gl::uniform_location(program, c"u_step"),
            1.0 / POSITION_STEPS,
        );
        gl::use_program(0);
        Ok(Self {
            program,
            bones: gl::uniform_location(program, c"u_bones"),
            detail,
            atlas,
            hand: gl::uniform_location(program, c"u_hand"),
            painted: gl::uniform_location(program, c"u_painted"),
            skeletons,
            projection: gl::uniform_location(program, c"u_proj"),
            model: gl::uniform_location(program, c"u_model"),
            attributes: [
                gl::attribute_location(program, c"a_pos"),
                gl::attribute_location(program, c"a_normal"),
                gl::attribute_location(program, c"a_paint"),
                gl::attribute_location(program, c"a_skin"),
            ],
            buffer,
            indices,
            loaded,
        })
    }

    fn draw(&self, item: &Loaded, projection: &[f32; 16], scene: &Scene) {
        gl::clear_depth();
        gl::configure_3d_state();
        gl::use_program(self.program);
        gl::set_matrix(self.projection, projection);
        gl::bind_array_buffer(self.buffer);
        gl::bind_texture(1, item.paint);
        gl::bind_texture(0, self.detail);
        // Guns follow the root bone, which every pose leaves still.
        gl::set_matrices(self.bones, &[IDENTITY; BONES]);
        gl::bind_index_buffer(self.indices);
        for &(piece, matrix) in &scene.items[..scene.len] {
            let range = item.pieces[piece];
            if range.count > 0 {
                let posed = match piece {
                    TRIGGER => Some((Some(item.trigger), &scene.poses[0])),
                    HAND => Some((item.free, &scene.poses[1])),
                    _ => None,
                };
                if let Some((Some(hand), pose)) = posed {
                    let bones = self.skeletons[hand.index()].bones(pose);
                    gl::set_matrices(self.bones, &bones);
                }
                gl::set_matrix(self.model, &matrix);
                let own = matches!(piece, GUN | MAG | BOLT);
                gl::set_float(self.painted, if own { 1.0 } else { 0.0 });
                let flesh = matches!(piece, TRIGGER | HAND);
                gl::set_float(self.hand, if flesh { 1.0 } else { 0.0 });
                gl::bind_texture(1, if flesh { self.atlas } else { item.paint });
                self.point_at(range.base);
                gl::draw_elements(range.first, range.count);
            }
        }
        for location in self.attributes {
            gl::disable_vertex_attribute(location);
        }
        gl::bind_index_buffer(0);
        gl::bind_array_buffer(0);
        gl::use_program(0);
    }

    /// Points the attributes at the mesh whose vertices start at `base`, so
    /// that 16-bit indices reach every mesh of the shared buffer.
    fn point_at(&self, base: usize) {
        let fields = [
            (3, Component::Short, 0),
            (3, Component::UnitByte, 8),
            (4, Component::UnitUnsignedByte, 12),
            (4, Component::UnsignedByte, 16),
        ];
        for (location, (size, component, offset)) in self.attributes.iter().zip(fields) {
            gl::enable_packed_vertex_attribute(
                *location,
                size,
                component,
                STRIDE,
                base * STRIDE + offset,
            );
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        gl::delete_buffer(self.buffer);
        gl::delete_buffer(self.indices);
        gl::delete_texture(self.detail);
        gl::delete_texture(self.atlas);
        for item in &self.loaded {
            gl::delete_texture(item.paint);
        }
        gl::delete_program(self.program);
    }
}

/// The off-centre projection of the weapon for a field of `fov` degrees across
/// 4:3 and a screen of `aspect`.
fn lens(fov: f32, aspect: f32) -> [f32; 16] {
    let mut m = perspective_4_3(fov, aspect, 0.5, 80.0).m;
    // Column 2 is divided by `-z`, so it moves the whole picture.
    m[8] = -LENS_SHIFT[0] * (4.0 / 3.0) / aspect;
    m[9] = -LENS_SHIFT[1];
    m
}

/// Column-major rigid transform: roll, then pitch, then yaw, then translation.
/// `position` is `(x right, y up, z ahead)`; positive pitch raises the muzzle
/// and positive yaw turns it towards the centre of the screen.
fn placement(position: [f32; 3], pitch: f32, yaw: f32, roll: f32) -> [f32; 16] {
    let (sp, cp) = (sin_deg(pitch), cos_deg(pitch));
    let (sy, cy) = (sin_deg(yaw), cos_deg(yaw));
    let (sr, cr) = (sin_deg(roll), cos_deg(roll));
    // Columns of Ry * Rx * Rz.
    [
        cy * cr + sy * sp * sr,
        cp * sr,
        -sy * cr + cy * sp * sr,
        0.0,
        -cy * sr + sy * sp * cr,
        cp * cr,
        sy * sr + cy * sp * cr,
        0.0,
        sy * cp,
        -sp,
        cy * cp,
        0.0,
        position[0],
        position[1],
        -position[2],
        1.0,
    ]
}

/// Ticks of the draw animation: the switch and draw block of `8c`.
const DRAW_TICKS: f32 = 38.0;
/// Ticks a thrown case stays on screen.
const CASE_TICKS: u8 = 22;
/// Most transforms of one frame: the five pieces and the cases.
const MAX_ITEMS: usize = 9;

const GUN: usize = 0;
const MAG: usize = 1;
const HAND: usize = 2;
const BOLT: usize = 3;
const CASING: usize = 4;
const TRIGGER: usize = 5;

/// The pieces of one frame with their transforms.
#[derive(Debug)]
struct Scene {
    items: [(usize, [f32; 16]); MAX_ITEMS],
    len: usize,
    /// Finger poses of the trigger hand and of the free one.
    poses: [Pose; 2],
}

impl Scene {
    fn push(&mut self, piece: usize, matrix: [f32; 16]) {
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = (piece, matrix);
            self.len += 1;
        }
    }
}

/// `0` before `from`, `1` after `to`, eased in between.
fn ease(from: f32, to: f32, t: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Rises from `a` to `b`, stays, and falls from `c` to `d`.
fn window(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    ease(a, b, t) - ease(c, d, t)
}

/// `base` moved by `offset` in model space, `(x, y, z ahead)`.
fn moved(base: &[f32; 16], offset: [f32; 3]) -> [f32; 16] {
    let mut out = *base;
    for row in 0..3 {
        out[12 + row] +=
            base[row] * offset[0] + base[4 + row] * offset[1] - base[8 + row] * offset[2];
    }
    out
}

fn mix(terms: &[([f32; 3], f32)]) -> [f32; 3] {
    core::array::from_fn(|axis| terms.iter().map(|(v, k)| v[axis] * k).sum())
}

fn towards(to: [f32; 3], from: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|axis| to[axis] - from[axis])
}

/// Animation state and video resources of the weapon of the local player.
#[derive(Debug, Default)]
pub struct ViewModel {
    gpu: Option<Gpu>,
    weapon: Option<WeaponId>,
    /// Field of view chosen by the player; `0` until then, which is the
    /// narrowest.
    fov: u8,
    kick: u8,
    flash: u8,
    tracer: u8,
    shots: u32,
    /// Ticks since the weapon came to hand and since the last shot.
    age: u16,
    since_shot: u16,
    /// Ticks left of the running reload, and its length.
    reload_left: u32,
    reload_total: u32,
    /// Ticks left of the dip the viewmodel takes when the player lands.
    dip: u8,
    /// Whether the player was in the air at the previous tick.
    airborne: bool,
    /// Walk cycle in degrees and how strong it is.
    phase: f32,
    sway: f32,
    /// Slow breathing cycle in degrees.
    breath: f32,
    /// How far the weapon trails behind the view, and the last view angles.
    trail: (f32, f32),
    look: (f32, f32),
    /// Age of each thrown case; `0` is a free slot.
    cases: [u8; 4],
}

impl ViewModel {
    /// Builds every model and uploads it. Call once, with a GL context.
    ///
    /// # Errors
    ///
    /// The driver refused the shader or a buffer.
    pub fn load(&mut self) -> Result<(), gl::GlError> {
        self.gpu = Some(Gpu::new()?);
        Ok(())
    }

    /// Sets the field of view of the weapon, in degrees across 4:3.
    pub fn set_fov(&mut self, degrees: u8) {
        self.fov = degrees;
    }

    /// Advances one 64 Hz tick. `reload_left` is the ticks left of a running
    /// reload (`0` for none), `speed` the horizontal speed of the player,
    /// `look` its yaw and pitch in degrees, and `airborne` whether it has left
    /// the ground.
    pub fn tick(
        &mut self,
        weapon: Option<WeaponId>,
        reload_left: u32,
        speed: f32,
        look: (f32, f32),
        airborne: bool,
    ) {
        if weapon != self.weapon {
            self.weapon = weapon;
            self.age = 0;
            self.since_shot = u16::MAX;
            self.kick = 0;
            self.flash = 0;
            self.tracer = 0;
            self.reload_total = 0;
        }
        // Touching down after a jump drops the viewmodel and springs it back.
        if self.airborne && !airborne {
            self.dip = LAND_TICKS;
        }
        self.airborne = airborne;
        self.dip = self.dip.saturating_sub(1);
        self.age = self.age.saturating_add(1);
        self.since_shot = self.since_shot.saturating_add(1);
        self.kick = self.kick.saturating_sub(1);
        self.flash = self.flash.saturating_sub(1);
        self.tracer = self.tracer.saturating_sub(1);
        if reload_left == 0 {
            self.reload_total = 0;
        } else if reload_left >= self.reload_total {
            self.reload_total = reload_left + 1;
        }
        self.reload_left = reload_left;
        for case in &mut self.cases {
            if *case > 0 {
                *case = if *case >= CASE_TICKS { 0 } else { *case + 1 };
            }
        }
        let pace = if speed.is_finite() {
            (speed / 250.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.sway += (pace - self.sway) * 0.12;
        self.phase = (self.phase + 8.0 * pace) % 360.0;
        self.breath = (self.breath + 1.3) % 360.0;
        let turn = (look.0 - self.look.0 + 540.0).rem_euclid(360.0) - 180.0;
        let tilt = look.1 - self.look.1;
        self.look = look;
        self.trail = (
            (self.trail.0 * 0.82 + turn * 0.16).clamp(-5.0, 5.0),
            (self.trail.1 * 0.82 + tilt * 0.16).clamp(-4.0, 4.0),
        );
    }

    /// Records a shot (or a knife swing).
    pub fn shoot(&mut self) {
        self.kick = KICK_TICKS;
        self.since_shot = 0;
        self.shots = self.shots.wrapping_add(1);
        if !matches!(self.weapon, Some(WeaponId::Knife | WeaponId::C4) | None) {
            self.flash = FLASH_TICKS;
            self.tracer = TRACER_TICKS;
            if let Some(slot) = self.cases.iter_mut().find(|case| **case == 0) {
                *slot = 1;
            }
        }
    }

    /// Progress of the reload, `0..1`, while one runs.
    fn reloading(&self) -> Option<f32> {
        (self.reload_total > 0).then(|| 1.0 - self.reload_left as f32 / self.reload_total as f32)
    }

    /// The finger poses of this frame: `[trigger hand, free hand]`.
    ///
    /// Trigger hand digits are middle, ring, little, index and thumb; the free
    /// hand has its fingers first and the thumb after them.
    fn poses(&self, weapon: WeaponId) -> [Pose; 2] {
        let breath = 1.5 * sin_deg(self.breath);
        let mut trigger = [breath * 0.3; 5];
        let mut free = [breath; 5];
        let knife = weapon == WeaponId::Knife;
        let category = weapon_data(weapon).category;

        // Fingers close onto the weapon one after another as it is drawn.
        let drawn = f32::from(self.age) / DRAW_TICKS;
        for (digit, (a, b)) in trigger.iter_mut().zip(free.iter_mut()).enumerate() {
            let late = digit as f32 * 0.035;
            let open = 1.0 - ease(0.25 + late, 0.6 + late, drawn);
            if !knife {
                *a -= 30.0 * open;
            }
            *b -= 55.0 * open;
        }

        if knife {
            let swing = f32::from(self.kick) / f32::from(KICK_TICKS);
            trigger = trigger.map(|curl| curl + 10.0 * swing);
        } else {
            // The index squeezes the trigger.
            let t = f32::from(self.since_shot);
            trigger[3] += 24.0 * window(t, 0.0, 1.0, 3.0, 9.0);
        }

        let Some(t) = self.reloading() else {
            return [trigger, free];
        };
        // Index off the trigger, thumb to the magazine release.
        trigger[3] -= 22.0 * window(t, 0.02, 0.12, 0.82, 0.95);
        trigger[4] -= 28.0 * window(t, 0.14, 0.2, 0.3, 0.36);
        if category == WeaponCategory::Shotgun && weapon != WeaponId::Mag7 {
            // Pinch each shell and push it home with the thumb.
            let loading = window(t, 0.08, 0.14, 0.8, 0.86);
            let shell = ((t - 0.12) / 0.17).clamp(0.0, 3.999).fract();
            let push = window(shell, 0.5, 0.7, 0.8, 0.95);
            for curl in &mut free[..4] {
                *curl += loading * (-15.0 + 35.0 * window(shell, 0.0, 0.2, 0.7, 0.85));
            }
            free[4] += loading * 30.0 * push;
            return [trigger, free];
        }
        for (digit, curl) in free.iter_mut().enumerate() {
            let t = t - digit as f32 * 0.008;
            // Let go, close round the old magazine, drop it, take the new one.
            *curl -= 45.0 * window(t, 0.02, 0.09, 0.14, 0.21);
            *curl += 16.0 * window(t, 0.17, 0.23, 0.4, 0.45);
            *curl -= 35.0 * window(t, 0.42, 0.46, 0.48, 0.52);
            *curl += 16.0 * window(t, 0.5, 0.54, 0.6, 0.64);
            // A flat palm slaps it home.
            *curl -= 60.0 * window(t, 0.63, 0.68, 0.71, 0.76);
            // Two fingers hook the charging handle, the rest stay out.
            let rack = window(t, 0.77, 0.83, 0.9, 0.97);
            *curl += if digit < 2 { 28.0 } else { -28.0 } * rack;
        }
        // The thumb is the last digit of the hand.
        free[4] += 14.0 * window(t, 0.18, 0.24, 0.58, 0.64);
        [trigger, free]
    }

    /// Every piece of this frame for a model with the points of `rig`.
    #[allow(clippy::too_many_lines)] // the keyframes of one pose read together
    fn scene(&self, weapon: WeaponId, rig: &Rig) -> Scene {
        let kick = f32::from(self.kick) / f32::from(KICK_TICKS);
        let punch = kick * kick;
        let knife = weapon == WeaponId::Knife;
        // The MAG-7 is the one shotgun fed by a box.
        let shotgun =
            weapon_data(weapon).category == WeaponCategory::Shotgun && weapon != WeaponId::Mag7;
        let pump = matches!(weapon, WeaponId::Nova | WeaponId::Mag7 | WeaponId::SawedOff);
        let bolt_action = matches!(weapon, WeaponId::Awp | WeaponId::Ssg08);

        let mut position = [
            rig.anchor[0] + self.sway * 0.16 * sin_deg(self.phase),
            rig.anchor[1]
                + self.sway * 0.12 * sin_deg(self.phase * 2.0)
                + 0.03 * sin_deg(self.breath),
            rig.anchor[2],
        ];
        let (mut pitch, mut yaw, mut roll) = (-self.trail.1, 6.5 + self.trail.0, 0.0);

        // Coming to hand.
        let drawn = f32::from(self.age) / DRAW_TICKS;
        let raise = 1.0 - ease(0.0, 0.6, drawn);
        position[1] -= 5.0 * raise;
        pitch -= 40.0 * raise;
        roll -= 35.0 * raise;

        let mut hand = [0.0; 3];
        let mut mag = [0.0; 3];
        let mut bolt = 0.0;
        let mut show_mag = !shotgun;
        let to_handle = towards(rig.handle, rig.grip);

        if weapon == WeaponId::C4 {
            // Tipped back so the keypad faces the player.
            pitch += 30.0;
            yaw -= 6.5;
        }

        if knife {
            // A slash across the view; the resting blade tilts inwards, and
            // drawing it twirls it once.
            position[0] -= 2.6 * kick;
            position[2] += 2.0 * kick;
            pitch += 58.0 - 62.0 * kick;
            yaw += 20.0 + 34.0 * kick;
            roll += -8.0 + 62.0 * kick + 360.0 * (1.0 - ease(0.1, 0.9, drawn));
        } else {
            position[1] += 0.12 * punch;
            position[2] -= 1.1 * punch;
            pitch += 5.0 * punch;
            roll -= 2.0 * punch;
            // Rack the weapon at the end of the draw.
            let reach = window(drawn, 0.45, 0.65, 0.82, 1.0);
            hand = mix(&[(to_handle, reach)]);
            bolt = -1.3 * window(drawn, 0.66, 0.75, 0.76, 0.84);
            if !pump && !bolt_action {
                bolt -= 1.1 * punch;
            }
        }

        // Working the bolt or the pump after a shot.
        let cycle = f32::from(self.since_shot) / 36.0;
        if pump {
            let back = -1.8 * window(cycle, 0.25, 0.5, 0.55, 0.8);
            bolt += back;
            hand[2] += back;
        } else if bolt_action {
            bolt -= 1.6 * window(cycle, 0.35, 0.55, 0.65, 0.85);
            roll += 10.0 * window(cycle, 0.25, 0.45, 0.75, 1.0);
        }

        if let Some(t) = self.reloading() {
            let tilt = window(t, 0.0, 0.14, 0.86, 1.0);
            position[0] -= 1.5 * tilt;
            position[1] += 3.0 * tilt;
            position[2] += 1.0 * tilt;
            pitch += 9.0 * tilt;
            yaw += 2.0 * tilt;
            roll += 14.0 * tilt;
            let to_well = towards(rig.well, rig.grip);
            if shotgun {
                // Four shells, one after the other, then the pump.
                let loading = window(t, 0.05, 0.14, 0.8, 0.86);
                let shell = ((t - 0.12) / 0.17).clamp(0.0, 3.999).fract();
                let away = 1.0 - window(shell, 0.0, 0.55, 0.8, 1.0);
                let down = [-0.8, -4.0, -0.5];
                hand = mix(&[(to_well, loading), (down, away * loading)]);
                mag = mix(&[(down, away), ([0.0, 0.0, 1.0], ease(0.55, 0.75, shell))]);
                show_mag = (0.12..0.8).contains(&t) && shell < 0.75;
                let back = -1.8 * window(t, 0.85, 0.9, 0.92, 0.97);
                bolt = back;
                hand[2] += back;
            } else {
                // Out where it can be seen, away, and back the same way. The
                // magazine of the P90 lies on top, so it leaves to the side.
                let (near, far) = if weapon == WeaponId::P90 {
                    ([-2.0, 0.6, 0.0], [-4.0, -5.0, 0.0])
                } else {
                    ([-1.3, -2.4, -0.2], [-1.0, -6.0, -1.0])
                };
                // Hand to the magazine, pull it out, push the new one in, rack.
                let out = window(t, 0.2, 0.32, 0.62, 0.7);
                let gone = window(t, 0.36, 0.45, 0.49, 0.58);
                let pulled = [(near, out), (far, gone)];
                let reach = window(t, 0.04, 0.18, 0.72, 0.8);
                let rack = window(t, 0.76, 0.83, 0.9, 1.0);
                mag = mix(&pulled);
                // Beside the magazine, not behind it.
                let beside = [to_well[0] - 0.7, to_well[1] - 0.4, to_well[2]];
                hand = mix(&[(beside, reach), pulled[0], pulled[1], (to_handle, rack)]);
                bolt = -1.3 * window(t, 0.83, 0.87, 0.88, 0.92);
                // The slap that seats the magazine.
                position[1] += 0.3 * window(t, 0.66, 0.7, 0.7, 0.77);
            }
        }

        // Landing: the viewmodel falls with the player, noses down with the
        // jolt and eases back up.
        let land = f32::from(self.dip) / f32::from(LAND_TICKS);
        let drop = land * land;
        position[1] -= 1.8 * drop;
        pitch -= 9.0 * drop;
        roll += 3.0 * drop;

        let base = placement(position, pitch, yaw, roll);
        let mut scene = Scene {
            items: [(GUN, base); MAX_ITEMS],
            len: 1,
            poses: self.poses(weapon),
        };
        if show_mag {
            scene.push(MAG, moved(&base, mag));
        }
        scene.push(TRIGGER, base);
        scene.push(HAND, moved(&base, mix(&[(hand, 1.0), (rig.support, 1.0)])));
        scene.push(BOLT, moved(&base, [0.0, 0.0, bolt]));
        for &age in &self.cases {
            // A pump or bolt gun throws its case when it is worked.
            let delay = if pump || bolt_action { 14 } else { 0 };
            if age == 0 || age <= delay {
                continue;
            }
            let a = f32::from(age - delay);
            let at = moved(
                &base,
                [
                    0.9 + 0.36 * a,
                    0.9 + 0.24 * a - 0.022 * a * a,
                    0.6 - 0.04 * a,
                ],
            );
            scene.push(
                CASING,
                placement(
                    [at[12], at[13], -at[14]],
                    23.0 * a,
                    70.0 + 17.0 * a,
                    31.0 * a,
                ),
            );
        }
        scene
    }

    fn current(&self) -> Option<(&Gpu, &Loaded)> {
        let gpu = self.gpu.as_ref()?;
        let weapon = self.weapon?;
        let item = gpu.loaded.iter().find(|item| item.weapon == weapon)?;
        Some((gpu, item))
    }

    /// Draws the weapon over the world and under the HUD.
    pub fn draw(&self, renderer: &mut Renderer) {
        let Some((gpu, item)) = self.current() else {
            return;
        };
        let (width, height) = renderer.size();
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let fov = f32::from(self.fov.clamp(MIN_WEAPON_FOV, MAX_WEAPON_FOV));
        let projection = lens(fov, aspect);
        let scene = self.scene(item.weapon, &item.rig);
        gpu.draw(item, &projection, &scene);

        if self.flash == 0 && self.tracer == 0 {
            return;
        }
        // The muzzle on screen, with the matrices the model was drawn with.
        let model = scene.items[0].1;
        let muzzle = item.rig.muzzle;
        let local = [muzzle[0], muzzle[1], -muzzle[2]];
        let eye: [f32; 3] = core::array::from_fn(|row| {
            model[row] * local[0]
                + model[row + 4] * local[1]
                + model[row + 8] * local[2]
                + model[row + 12]
        });
        let depth = (-eye[2]).max(0.5);
        let tip = [
            width as f32 * 0.5 * (1.0 + projection[0] * eye[0] / depth - projection[8]),
            height as f32 * 0.5 * (1.0 - projection[5] * eye[1] / depth + projection[9]),
        ];
        let centre = [width as f32 * 0.5, height as f32 * 0.5];
        let quiet = matches!(
            item.weapon,
            WeaponId::UspS | WeaponId::M4A1S | WeaponId::Mp5
        );
        let mut frame = Frame::new();
        if self.tracer > 0 && !quiet {
            tracer(&mut frame, tip, centre, self.tracer);
        }
        if self.flash > 0 {
            let strength = f32::from(self.flash) / f32::from(FLASH_TICKS);
            // A wider lens shows the muzzle smaller, and its flash with it.
            let lens = focal(fov) / focal(f32::from(MIN_WEAPON_FOV));
            let size = height as f32 * lens * if quiet { 0.025 } else { 0.07 };
            flash(&mut frame, tip, size * (0.6 + 0.4 * strength), self.shots);
        }
        let shapes = renderer.begin_2d();
        for &(quad, color) in &frame.quads[..frame.len] {
            shapes.quad(quad, color);
        }
        renderer.end_2d();
    }
}

/// The quads of the flash and the tracer.
struct Frame {
    quads: [(Quad, [f32; 4]); 6],
    len: usize,
}

impl Frame {
    fn new() -> Self {
        Self {
            quads: [(Quad::EMPTY, [0.0; 4]); 6],
            len: 0,
        }
    }

    fn push(&mut self, corners: [[f32; 2]; 4], color: [f32; 4]) {
        if let Some(slot) = self.quads.get_mut(self.len) {
            *slot = (Quad::new(corners), color);
            self.len += 1;
        }
    }
}

/// A short bright streak that leaves the muzzle towards the crosshair.
fn tracer(frame: &mut Frame, from: [f32; 2], to: [f32; 2], left: u8) {
    let gone = 1.0 - f32::from(left) / f32::from(TRACER_TICKS);
    let at = |t: f32| {
        [
            from[0] + (to[0] - from[0]) * t,
            from[1] + (to[1] - from[1]) * t,
        ]
    };
    let (tail, head) = (at(gone * 0.8), at((gone * 0.8 + 0.35).min(0.97)));
    // Thick by the muzzle, thin far away; the width is applied across the path.
    let (dx, dy) = (head[0] - tail[0], head[1] - tail[1]);
    let flat = dx.abs() > dy.abs();
    let (wide, thin) = (2.5, 0.8);
    let side = |p: [f32; 2], w: f32| {
        if flat {
            [p[0], p[1] + w]
        } else {
            [p[0] + w, p[1]]
        }
    };
    frame.push(
        [
            side(tail, -wide),
            side(head, -thin),
            side(head, thin),
            side(tail, wide),
        ],
        [1.0, 0.78, 0.35, 0.75],
    );
}

/// A four-point star, orange outside and pale inside.
fn flash(frame: &mut Frame, at: [f32; 2], size: f32, shot: u32) {
    let turned = shot % 2 == 1;
    let star = |frame: &mut Frame, long: f32, short: f32, color: [f32; 4]| {
        let (a, b) = if turned {
            ([long * 0.7, long * 0.7], [-short * 0.7, short * 0.7])
        } else {
            ([long, 0.0], [0.0, short])
        };
        for (u, v) in [(a, b), ([-a[1], a[0]], [-b[1], b[0]])] {
            frame.push(
                [
                    [at[0] - u[0], at[1] - u[1]],
                    [at[0] + v[0], at[1] + v[1]],
                    [at[0] + u[0], at[1] + u[1]],
                    [at[0] - v[0], at[1] - v[1]],
                ],
                color,
            );
        }
    };
    star(frame, size, size * 0.28, [1.0, 0.50, 0.08, 0.85]);
    star(frame, size * 0.55, size * 0.2, [1.0, 0.93, 0.70, 0.95]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: (f32, f32) = (0.0, 0.0);

    fn held(weapon: WeaponId) -> ViewModel {
        let mut view = ViewModel::default();
        for _ in 0..90 {
            view.tick(Some(weapon), 0, 0.0, STILL, false);
        }
        view
    }

    fn place(view: &ViewModel, weapon: WeaponId, piece: usize) -> Option<[f32; 16]> {
        let scene = view.scene(weapon, &Rig::of(&models::build(weapon)));
        scene.items[..scene.len]
            .iter()
            .find(|item| item.0 == piece)
            .map(|item| item.1)
    }

    #[test]
    fn every_weapon_builds_a_sound_mesh_within_budget() {
        let hands = Hand::ALL.map(|hand| hands::build(hand).0);
        for weapon in WeaponId::ALL {
            let model = models::build(weapon);
            let parts = &model.parts;
            let trigger = &hands[model.trigger.index()];
            let free = model.free.map(|hand| &hands[hand.index()]);
            let mut meshes = Vec::from([&parts.gun, &parts.mag, &parts.bolt, trigger]);
            meshes.extend(free);
            let count: usize = meshes.iter().map(|m| m.vertices()).sum();
            assert!(count > 100 && count.is_multiple_of(3), "{weapon:?} {count}");
            // Cheap for the 310M: under 20 000 triangles, in static memory.
            assert!(count < 60_000, "{weapon:?} {count}");
            assert!(meshes.iter().all(|m| m.data.iter().all(|v| v.is_finite())));
        }
    }

    #[test]
    fn the_reload_takes_the_magazine_out_and_puts_it_back() {
        let weapon = WeaponId::Ak47;
        let mut view = held(weapon);
        let rest = place(&view, weapon, MAG);
        for left in (44..=100).rev() {
            view.tick(Some(weapon), left, 0.0, STILL, false);
        }
        let (gun, mag) = (place(&view, weapon, GUN), place(&view, weapon, MAG));
        let (gun, mag) = (gun.expect("gun"), mag.expect("magazine"));
        assert!(
            gun[13] - mag[13] > 3.0,
            "the magazine is well below the gun"
        );
        for left in (0..44).rev() {
            view.tick(Some(weapon), left, 0.0, STILL, false);
        }
        let after = place(&view, weapon, MAG).expect("magazine");
        assert!((after[13] - rest.expect("magazine")[13]).abs() < 0.1);
    }

    /// `true` if a ball of `radius` at `p` of a piece drawn with `matrix` is
    /// wholly outside the picture.
    fn unseen(p: [f32; 3], radius: f32, matrix: &[f32; 16], lens: &[f32; 16]) -> bool {
        let local = [p[0], p[1], -p[2]];
        let eye: [f32; 3] = core::array::from_fn(|row| {
            matrix[row] * local[0]
                + matrix[row + 4] * local[1]
                + matrix[row + 8] * local[2]
                + matrix[row + 12]
        });
        // Behind the near plane, or far enough past an edge.
        let depth = -eye[2];
        if depth + radius < 0.5 {
            return true;
        }
        let depth = depth.max(0.5);
        let x = lens[0] * eye[0] / depth - lens[8];
        let y = lens[5] * eye[1] / depth - lens[9];
        x.abs() > 1.0 + lens[0] * radius / depth || y.abs() > 1.0 + lens[5] * radius / depth
    }

    #[test]
    fn no_field_of_view_or_screen_shows_where_an_arm_ends() {
        let lenses: Vec<[f32; 16]> = [MIN_WEAPON_FOV, MAX_WEAPON_FOV]
            .into_iter()
            .flat_map(|fov| {
                [5.0 / 4.0, 4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0].map(|a| lens(f32::from(fov), a))
            })
            .collect();
        for weapon in WeaponId::ALL {
            let model = models::build(weapon);
            let rig = Rig::of(&model);
            let mut view = ViewModel::default();
            // Drawing it, standing, shooting and reloading.
            for tick in 0..420_u32 {
                // The knife and the bomb have nothing to reload.
                let fed = !matches!(weapon, WeaponId::Knife | WeaponId::C4);
                let reload = if fed && (100..260).contains(&tick) {
                    260 - tick
                } else {
                    0
                };
                view.tick(Some(weapon), reload, 250.0, (0.0, 0.0), false);
                if tick == 300 {
                    view.shoot();
                }
                let scene = view.scene(weapon, &rig);
                for &(piece, matrix) in &scene.items[..scene.len] {
                    let hand = match piece {
                        TRIGGER => model.trigger,
                        HAND => match model.free {
                            Some(hand) => hand,
                            None => continue,
                        },
                        _ => continue,
                    };
                    let (ends, radius) = hands::arm_ends(hand);
                    for (end, lens) in ends.iter().flat_map(|e| lenses.iter().map(move |l| (e, l)))
                    {
                        assert!(
                            unseen(*end, radius, &matrix, lens),
                            "{weapon:?} {hand:?} tick {tick} lens {} {}",
                            lens[5],
                            lens[0],
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_fingers_move_during_a_reload_and_on_a_shot() {
        let weapon = WeaponId::Ak47;
        let mut view = held(weapon);
        let rest = view.poses(weapon);
        view.shoot();
        view.tick(Some(weapon), 0, 0.0, STILL, false);
        view.tick(Some(weapon), 0, 0.0, STILL, false);
        assert!(
            view.poses(weapon)[0][3] > rest[0][3] + 10.0,
            "trigger pulled"
        );
        for left in (90..=100).rev() {
            view.tick(Some(weapon), left, 0.0, STILL, false);
        }
        assert!(view.poses(weapon)[1][0] < rest[1][0] - 20.0, "hand opened");
    }

    #[test]
    fn drawing_starts_below_and_ends_at_rest() {
        let mut view = ViewModel::default();
        view.tick(Some(WeaponId::Glock), 0, 0.0, STILL, false);
        let start = place(&view, WeaponId::Glock, GUN).expect("gun")[13];
        let rest = place(&held(WeaponId::Glock), WeaponId::Glock, GUN).expect("gun")[13];
        assert!(start < rest - 3.0);
    }

    #[test]
    fn landing_drops_the_viewmodel_and_it_settles_back() {
        let weapon = WeaponId::Ak47;
        let mut view = held(weapon);
        let rest = place(&view, weapon, GUN).expect("gun")[13];
        // One tick in the air, then the floor takes the weight.
        view.tick(Some(weapon), 0, 0.0, STILL, true);
        view.tick(Some(weapon), 0, 0.0, STILL, false);
        let down = place(&view, weapon, GUN).expect("gun");
        assert!(down[13] < rest - 1.0, "{down:?} vs {rest}");
        // `-sin(pitch)` is the second entry of the third column: the muzzle
        // noses down with the jolt instead of staying level.
        assert!(down[9] > 0.05, "{down:?} did not nose down");
        for _ in 0..LAND_TICKS {
            view.tick(Some(weapon), 0, 0.0, STILL, false);
        }
        let settled = place(&view, weapon, GUN).expect("gun")[13];
        assert!((settled - rest).abs() < 0.15, "{settled} vs {rest}");
    }

    #[test]
    fn a_shot_flashes_and_throws_a_case_but_a_knife_does_not() {
        for (weapon, fires) in [(WeaponId::Ak47, true), (WeaponId::Knife, false)] {
            let mut view = held(weapon);
            view.shoot();
            view.tick(Some(weapon), 0, 0.0, STILL, false);
            assert_eq!(view.flash > 0, fires);
            assert_eq!(place(&view, weapon, CASING).is_some(), fires);
        }
    }
}
