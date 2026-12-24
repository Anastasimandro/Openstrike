// Copyright (c) 2026 OpenStrike Project
// md2.rs is part of OpenStrike.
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

//! MD2 parser and animation tests of task `14b-2`: the two generated team
//! models, the four clips, frame interpolation, animation selection, every
//! malformed-input class and zero allocation of the per-tick queries.

#[path = "support/counting_alloc.rs"]
mod counting_alloc;

use counting_alloc::{assert_no_alloc, CountingAlloc};
use openstrike_core::math::Vec3;
use openstrike_core::md2::{
    md2_to_world, select_animation, Md2Animation, Md2Error, Md2FramePose, Md2Model,
    MD2_DIE_FRAME_TICKS, MD2_IDLE_FRAME_TICKS, MD2_RUN_FRAME_TICKS, MD2_RUN_SPEED_THRESHOLD,
    MD2_SHOOT_FRAME_TICKS,
};

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const PLAYER_CT: &[u8] = include_bytes!("../../../assets/models/player_ct.md2");
const PLAYER_T: &[u8] = include_bytes!("../../../assets/models/player_t.md2");

/// Number of fuzz-like random samples; cut for Miri.
#[cfg(not(miri))]
const RANDOM_SAMPLES: u32 = 2_000;
#[cfg(miri)]
const RANDOM_SAMPLES: u32 = 64;

/// Write a little-endian `i32` at `at`.
fn put_i32(bytes: &mut [u8], at: usize, value: i32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Write a little-endian `u16` at `at`.
fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

/// Write a little-endian `f32` at `at`.
fn put_f32(bytes: &mut [u8], at: usize, value: f32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn read_i32(bytes: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn assert_pose(pose: Option<Md2FramePose>, from: u16, to: u16, blend: f32) {
    let pose = pose.expect("the clip exists");
    assert_eq!(pose.from, from);
    assert_eq!(pose.to, to);
    assert!(
        (pose.blend - blend).abs() < 1e-6,
        "expected blend {blend}, got {}",
        pose.blend
    );
}

#[test]
fn valid_team_models_load_with_four_clips() {
    for (bytes, expected_skin) in [(PLAYER_CT, "player_ct"), (PLAYER_T, "player_t")] {
        let bytes_name = String::from_utf8_lossy(&bytes[68..68 + 64]);
        assert!(
            bytes_name.contains(expected_skin),
            "skin name of {expected_skin}"
        );
        let model = Md2Model::parse(bytes).expect("the generated model must parse");
        assert_eq!(model.skin_size(), (64, 64));
        assert_eq!(model.vertex_count(), 144);
        assert_eq!(model.texcoords().len(), 4);
        assert_eq!(model.triangles().len(), 72);
        assert_eq!(model.frames().len(), 12);
        assert!(model.has_all_animations());
        assert_eq!(model.texcoords()[0].u, 0.0);
        assert_eq!(model.texcoords()[0].v, 0.0);
        assert_eq!(model.texcoords()[1].u, 0.0);
        assert_eq!(model.texcoords()[1].v, 1.0);
        assert_eq!(model.texcoords()[2].u, 1.0);
        assert_eq!(model.texcoords()[2].v, 1.0);

        let names: Vec<&str> = model.frames().iter().map(|frame| frame.name()).collect();
        assert_eq!(
            names,
            [
                "idle0", "idle1", "run0", "run1", "run2", "run3", "shoot0", "shoot1", "die0",
                "die1", "die2", "die3"
            ]
        );
        for frame in model.frames() {
            assert_eq!(frame.vertices.len(), 144);
            for vertex in &frame.vertices {
                assert!(vertex.position.x.is_finite());
                assert!(vertex.position.y.is_finite());
                assert!(vertex.position.z.is_finite());
                assert!(vertex.normal_index < 162);
            }
        }
        for triangle in model.triangles() {
            for index in triangle.vertices {
                assert!(usize::from(index) < model.vertex_count());
            }
            for index in triangle.texcoords {
                assert!(usize::from(index) < model.texcoords().len());
            }
        }

        let clips = [
            (Md2Animation::Idle, 0, 2),
            (Md2Animation::Run, 2, 4),
            (Md2Animation::Shoot, 6, 2),
            (Md2Animation::Die, 8, 4),
        ];
        for (animation, first, count) in clips {
            let clip = model.clip(animation).expect("all four clips exist");
            assert_eq!(clip.first_frame, first, "{} first frame", animation.name());
            assert_eq!(clip.frame_count, count, "{} frame count", animation.name());
        }
        assert!(model.estimated_bytes() < 256 * 1024);
    }
}

#[test]
fn axis_mapping_preserves_handedness_and_forward_up() {
    // MD2 +X forward -> game -Z forward; +Y left -> -X right; +Z up -> +Y.
    assert_eq!(
        md2_to_world(Vec3::new(1.0, 0.0, 0.0)),
        Vec3::new(0.0, 0.0, -1.0)
    );
    assert_eq!(
        md2_to_world(Vec3::new(0.0, 1.0, 0.0)),
        Vec3::new(-1.0, 0.0, 0.0)
    );
    assert_eq!(
        md2_to_world(Vec3::new(0.0, 0.0, 1.0)),
        Vec3::new(0.0, 1.0, 0.0)
    );
    // A proper rotation keeps the right-handed cross product: x × y = z.
    let x = md2_to_world(Vec3::new(1.0, 0.0, 0.0));
    let y = md2_to_world(Vec3::new(0.0, 1.0, 0.0));
    let z = md2_to_world(Vec3::new(0.0, 0.0, 1.0));
    assert_eq!(x.cross(y), z);
}

#[test]
fn frame_pose_interpolates_loops_and_holds_die() {
    let model = Md2Model::parse(PLAYER_CT).expect("the generated model must parse");
    assert_eq!(MD2_IDLE_FRAME_TICKS, 16);
    assert_eq!(MD2_RUN_FRAME_TICKS, 6);
    assert_eq!(MD2_SHOOT_FRAME_TICKS, 5);
    assert_eq!(MD2_DIE_FRAME_TICKS, 8);

    // idle: clip frames 0..2, loops 1 -> 0.
    assert_pose(model.frame_pose(Md2Animation::Idle, 0), 0, 1, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Idle, 8), 0, 1, 0.5);
    assert_pose(model.frame_pose(Md2Animation::Idle, 16), 1, 0, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Idle, 31), 1, 0, 15.0 / 16.0);
    // Tick wrap keeps the phase (u32 modulo the clip cycle).
    assert_pose(model.frame_pose(Md2Animation::Idle, 32), 0, 1, 0.0);

    // run: clip frames 2..6, loops 5 -> 2.
    assert_pose(model.frame_pose(Md2Animation::Run, 0), 2, 3, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Run, 3), 2, 3, 0.5);
    assert_pose(model.frame_pose(Md2Animation::Run, 6), 3, 4, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Run, 18), 5, 2, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Run, 21), 5, 2, 0.5);

    // shoot: clip frames 6..8, loops 7 -> 6.
    assert_pose(model.frame_pose(Md2Animation::Shoot, 0), 6, 7, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Shoot, 5), 7, 6, 0.0);

    // die: clip frames 8..12, plays once and holds the last frame 11.
    assert_pose(model.frame_pose(Md2Animation::Die, 0), 8, 9, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Die, 8), 9, 10, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Die, 24), 11, 11, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Die, 45), 11, 11, 0.0);
    assert_pose(model.frame_pose(Md2Animation::Die, u32::MAX), 11, 11, 0.0);

    // The four clips give distinct frame ranges at tick 0.
    let poses: Vec<Md2FramePose> = Md2Animation::ALL
        .iter()
        .map(|animation| model.frame_pose(*animation, 0).expect("clip exists"))
        .collect();
    for (index, pose) in poses.iter().enumerate() {
        for other in poses.iter().skip(index + 1) {
            assert_ne!(pose.from, other.from, "two clips share a frame");
        }
    }
}

#[test]
fn animation_selection_follows_state() {
    assert_eq!(MD2_RUN_SPEED_THRESHOLD, 20.0);
    assert_eq!(select_animation(0.0, false, 100), Md2Animation::Idle);
    assert_eq!(select_animation(20.0, false, 100), Md2Animation::Idle);
    assert_eq!(select_animation(20.1, false, 100), Md2Animation::Run);
    assert_eq!(select_animation(250.0, false, 1), Md2Animation::Run);
    assert_eq!(select_animation(0.0, true, 100), Md2Animation::Shoot);
    assert_eq!(select_animation(250.0, true, 100), Md2Animation::Shoot);
    assert_eq!(select_animation(0.0, false, 0), Md2Animation::Die);
    assert_eq!(select_animation(250.0, true, 0), Md2Animation::Die);
    // Non-finite and negative speeds never select run.
    assert_eq!(select_animation(f32::NAN, false, 100), Md2Animation::Idle);
    assert_eq!(
        select_animation(f32::INFINITY, false, 100),
        Md2Animation::Idle
    );
    assert_eq!(select_animation(-50.0, false, 100), Md2Animation::Idle);
}

#[test]
fn scale_translate_and_axis_are_applied_to_frame_vertices() {
    let bytes = minimal_md2(
        &[MinimalFrame {
            scale: [0.5, 0.5, 0.5],
            translate: [1.0, 2.0, 3.0],
            vertex: [2, 4, 6, 7],
        }],
        &["idle0"],
    );
    let model = Md2Model::parse(&bytes).expect("minimal model parses");
    assert_eq!(model.vertex_count(), 1);
    assert_eq!(model.frames().len(), 1);
    let vertex = model.frames()[0].vertices[0];
    // Local MD2 (2, 4, 6) -> world (-4, 6, -2).
    assert_eq!(vertex.position, Vec3::new(-4.0, 6.0, -2.0));
    assert_eq!(vertex.normal_index, 7);
    assert_eq!(
        model
            .clip(Md2Animation::Idle)
            .expect("idle clip")
            .frame_count,
        1
    );
    assert!(model.clip(Md2Animation::Run).is_none());
    assert!(!model.has_all_animations());
    assert!(model.frame_pose(Md2Animation::Run, 0).is_none());
    assert_pose(model.frame_pose(Md2Animation::Idle, 999), 0, 0, 0.0);
}

#[test]
fn empty_frame_name_continues_the_previous_clip() {
    let frame = MinimalFrame {
        scale: [1.0, 1.0, 1.0],
        translate: [0.0, 0.0, 0.0],
        vertex: [0, 0, 0, 0],
    };
    let bytes = minimal_md2(&[frame, frame], &["run0", ""]);
    let model = Md2Model::parse(&bytes).expect("minimal model parses");
    let clip = model.clip(Md2Animation::Run).expect("run clip");
    assert_eq!(clip.first_frame, 0);
    assert_eq!(clip.frame_count, 2);
}

#[test]
fn malformed_inputs_return_errors() {
    assert_eq!(Md2Model::parse(&[]), Err(Md2Error::Truncated));
    assert_eq!(Md2Model::parse(b"IDP"), Err(Md2Error::Truncated));
    let mut bad_magic = PLAYER_CT.to_vec();
    bad_magic[0] = b'X';
    assert_eq!(Md2Model::parse(&bad_magic), Err(Md2Error::BadMagic));
    let mut bad_version = PLAYER_CT.to_vec();
    put_i32(&mut bad_version, 4, 7);
    assert_eq!(
        Md2Model::parse(&bad_version),
        Err(Md2Error::UnsupportedVersion)
    );

    // Every prefix shorter than the file fails cleanly.
    for length in [0_usize, 1, 4, 20, 67, 68, 100, 1_000, PLAYER_CT.len() - 1] {
        assert!(
            Md2Model::parse(&PLAYER_CT[..length]).is_err(),
            "prefix {length} must fail"
        );
    }

    // Counts over the limits.
    let mut too_many_vertices = PLAYER_CT.to_vec();
    put_i32(&mut too_many_vertices, 24, 10_000);
    assert_eq!(
        Md2Model::parse(&too_many_vertices),
        Err(Md2Error::LimitExceeded)
    );
    let mut too_many_frames = PLAYER_CT.to_vec();
    put_i32(&mut too_many_frames, 40, 10_000);
    assert_eq!(
        Md2Model::parse(&too_many_frames),
        Err(Md2Error::LimitExceeded)
    );
    let mut too_many_glcmds = PLAYER_CT.to_vec();
    put_i32(&mut too_many_glcmds, 36, 1_000_000);
    assert_eq!(
        Md2Model::parse(&too_many_glcmds),
        Err(Md2Error::LimitExceeded)
    );

    // Bad header values.
    let mut zero_skin = PLAYER_CT.to_vec();
    put_i32(&mut zero_skin, 8, 0);
    assert_eq!(Md2Model::parse(&zero_skin), Err(Md2Error::InvalidHeader));
    let mut negative_skin = PLAYER_CT.to_vec();
    put_i32(&mut negative_skin, 12, -64);
    assert_eq!(
        Md2Model::parse(&negative_skin),
        Err(Md2Error::InvalidHeader)
    );
    let mut zero_vertices = PLAYER_CT.to_vec();
    put_i32(&mut zero_vertices, 24, 0);
    assert_eq!(
        Md2Model::parse(&zero_vertices),
        Err(Md2Error::InvalidHeader)
    );
    let mut negative_framesize = PLAYER_CT.to_vec();
    put_i32(&mut negative_framesize, 16, -1);
    assert_eq!(
        Md2Model::parse(&negative_framesize),
        Err(Md2Error::InvalidFrameSize)
    );
    let mut wrong_framesize = PLAYER_CT.to_vec();
    put_i32(&mut wrong_framesize, 16, 615);
    assert_eq!(
        Md2Model::parse(&wrong_framesize),
        Err(Md2Error::InvalidFrameSize)
    );

    // Offsets outside the file.
    let mut bad_offset_end = PLAYER_CT.to_vec();
    put_i32(&mut bad_offset_end, 64, 999_999);
    assert_eq!(
        Md2Model::parse(&bad_offset_end),
        Err(Md2Error::InvalidOffset)
    );
    let mut bad_frames_offset = PLAYER_CT.to_vec();
    put_i32(&mut bad_frames_offset, 56, 100_000);
    assert_eq!(
        Md2Model::parse(&bad_frames_offset),
        Err(Md2Error::InvalidOffset)
    );
    let mut negative_frames_offset = PLAYER_CT.to_vec();
    put_i32(&mut negative_frames_offset, 56, -1);
    assert_eq!(
        Md2Model::parse(&negative_frames_offset),
        Err(Md2Error::InvalidOffset)
    );
    let mut bad_skin_offset = PLAYER_CT.to_vec();
    put_i32(&mut bad_skin_offset, 44, 9_000);
    assert_eq!(
        Md2Model::parse(&bad_skin_offset),
        Err(Md2Error::InvalidOffset)
    );

    // Invalid triangle indices.
    let offset_tris = read_i32(PLAYER_CT, 52) as usize;
    let num_vertices = read_i32(PLAYER_CT, 24) as u16;
    let mut bad_vertex_index = PLAYER_CT.to_vec();
    put_u16(&mut bad_vertex_index, offset_tris, num_vertices);
    assert_eq!(
        Md2Model::parse(&bad_vertex_index),
        Err(Md2Error::InvalidIndex)
    );
    let mut bad_texcoord_index = PLAYER_CT.to_vec();
    put_u16(&mut bad_texcoord_index, offset_tris + 6, 77);
    assert_eq!(
        Md2Model::parse(&bad_texcoord_index),
        Err(Md2Error::InvalidIndex)
    );

    // Invalid normal index and frame scale/translation.
    let offset_frames = read_i32(PLAYER_CT, 56) as usize;
    let mut bad_normal = PLAYER_CT.to_vec();
    bad_normal[offset_frames + 40 + 3] = 162;
    assert_eq!(Md2Model::parse(&bad_normal), Err(Md2Error::InvalidNormal));
    let mut normal_255 = PLAYER_CT.to_vec();
    normal_255[offset_frames + 40 + 3] = 255;
    assert_eq!(Md2Model::parse(&normal_255), Err(Md2Error::InvalidNormal));
    for scale in [0.0_f32, -0.5, f32::NAN, f32::INFINITY] {
        let mut bad_scale = PLAYER_CT.to_vec();
        put_f32(&mut bad_scale, offset_frames, scale);
        assert_eq!(
            Md2Model::parse(&bad_scale),
            Err(Md2Error::InvalidScale),
            "scale {scale}"
        );
    }
    for translate in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut bad_translate = PLAYER_CT.to_vec();
        put_f32(&mut bad_translate, offset_frames + 12, translate);
        assert_eq!(
            Md2Model::parse(&bad_translate),
            Err(Md2Error::InvalidScale),
            "translate {translate}"
        );
    }
}

#[test]
fn every_truncation_of_a_valid_model_is_rejected_without_panicking() {
    #[cfg(not(miri))]
    let lengths: Vec<usize> = (0..PLAYER_CT.len()).collect();
    #[cfg(miri)]
    let lengths: Vec<usize> = (0..=PLAYER_CT.len()).step_by(97).collect();
    for length in lengths {
        assert!(
            Md2Model::parse(&PLAYER_CT[..length]).is_err(),
            "truncated length {length} must be rejected"
        );
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut state = 0x9E37_79B9_u32;
    for sample in 0..RANDOM_SAMPLES {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let length = usize::try_from(state % 512).unwrap_or(0);
        let mut bytes = vec![0_u8; length];
        for (index, byte) in bytes.iter_mut().enumerate() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *byte = if index < 4 && sample % 3 == 0 {
                b"IDP2"[index]
            } else {
                (state >> 24) as u8
            };
        }
        let _ = Md2Model::parse(&bytes);
    }
}

#[test]
fn animation_queries_do_not_allocate() {
    let model = Md2Model::parse(PLAYER_CT).expect("the generated model must parse");
    assert_no_alloc(|| {
        for tick in 0_u32..256 {
            for animation in Md2Animation::ALL {
                let _ = model.frame_pose(animation, tick.wrapping_mul(1_000_003));
            }
            let _ = select_animation(
                (tick % 300) as f32,
                tick % 7 == 0,
                u8::try_from(tick % 101).unwrap_or(100),
            );
            let _ = md2_to_world(Vec3::new(1.0, 2.0, 3.0));
            let _ = model.clip(Md2Animation::Idle);
            let _ = model.has_all_animations();
            let _ = model.estimated_bytes();
        }
    });
}

#[derive(Clone, Copy)]
struct MinimalFrame {
    scale: [f32; 3],
    translate: [f32; 3],
    vertex: [u8; 4],
}

/// Builds a tiny valid MD2 with `frames.len()` frames, one vertex per frame,
/// one triangle repeating that vertex and one texture coordinate.
fn minimal_md2(frames: &[MinimalFrame], names: &[&str]) -> Vec<u8> {
    assert_eq!(frames.len(), names.len());
    let num_frames = frames.len();
    let frame_size = 40 + 4;
    let header_size = 68;
    let offset_skins = header_size;
    let offset_st = offset_skins + 64;
    let offset_tris = offset_st + 4;
    let offset_frames = offset_tris + 12;
    let offset_end = offset_frames + num_frames * frame_size;
    let mut bytes = vec![0_u8; offset_end];
    bytes[0..4].copy_from_slice(b"IDP2");
    put_i32(&mut bytes, 4, 8);
    put_i32(&mut bytes, 8, 64);
    put_i32(&mut bytes, 12, 64);
    put_i32(&mut bytes, 16, frame_size as i32);
    put_i32(&mut bytes, 20, 1);
    put_i32(&mut bytes, 24, 1);
    put_i32(&mut bytes, 28, 1);
    put_i32(&mut bytes, 32, 1);
    put_i32(&mut bytes, 36, 0);
    put_i32(&mut bytes, 40, num_frames as i32);
    put_i32(&mut bytes, 44, offset_skins as i32);
    put_i32(&mut bytes, 48, offset_st as i32);
    put_i32(&mut bytes, 52, offset_tris as i32);
    put_i32(&mut bytes, 56, offset_frames as i32);
    put_i32(&mut bytes, 60, offset_end as i32);
    put_i32(&mut bytes, 64, offset_end as i32);
    bytes[offset_skins..offset_skins + 4].copy_from_slice(b"sk.\0");
    put_u16(&mut bytes, offset_st, 0);
    put_u16(&mut bytes, offset_st + 2, 0);
    put_u16(&mut bytes, offset_tris, 0);
    put_u16(&mut bytes, offset_tris + 2, 0);
    put_u16(&mut bytes, offset_tris + 4, 0);
    put_u16(&mut bytes, offset_tris + 6, 0);
    put_u16(&mut bytes, offset_tris + 8, 0);
    put_u16(&mut bytes, offset_tris + 10, 0);
    for (index, frame) in frames.iter().enumerate() {
        let base = offset_frames + index * frame_size;
        put_f32(&mut bytes, base, frame.scale[0]);
        put_f32(&mut bytes, base + 4, frame.scale[1]);
        put_f32(&mut bytes, base + 8, frame.scale[2]);
        put_f32(&mut bytes, base + 12, frame.translate[0]);
        put_f32(&mut bytes, base + 16, frame.translate[1]);
        put_f32(&mut bytes, base + 20, frame.translate[2]);
        let name = names[index].as_bytes();
        bytes[base + 24..base + 24 + name.len()].copy_from_slice(name);
        let vertex = base + 40;
        bytes[vertex..vertex + 4].copy_from_slice(&frame.vertex);
    }
    bytes
}
