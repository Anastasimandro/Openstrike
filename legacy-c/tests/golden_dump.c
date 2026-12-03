// Copyright (c) 2026 OpenStrike Project
// golden_dump.c is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

/* Golden trace generator for OpenStrike C baseline.
 * Produces JSON traces with %.9g formatting for round-trip exact f32 values.
 * Built with -O0, no -ffast-math, SV_STEPSIZE overridable at compile time.
 *
 * Output directories (created at repo root):
 *   golden/math.json              — math functions with fixed inputs
 *   golden/map_sala_prueba.json   — map counts, bounds, spawns, zones, waypoints
 *   golden/astar.json             — paths for every ordered pair of 9 waypoints
 *   golden/collision.json         — floor hits, wall-block, step-up results
 *   golden/physics_step18/*.json  — per-tick physics state (SV_STEPSIZE=18)
 *   golden/physics_step32/*.json  — per-tick physics state (SV_STEPSIZE=32)
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <float.h>
#include "types.h"
#include "renderer/math.h"
#include "map/map.h"
#include "map/map_zones.h"
#include "map/waypoints.h"
#include "physics/pmove.h"
#include "physics/collision.h"
#include "physics/phys_log.h"

/* ─── Constants ────────────────────────────────────────────────────────────── */

#define GOLDEN_DIR "golden"
#define PHYSICS_DIR_18 "golden/physics_step18"
#define PHYSICS_DIR_32 "golden/physics_step32"
#define MAX_PHYSICS_TICKS 512
#define TICK_DT (1.0f / 64.0f)

/* ─── Helpers ──────────────────────────────────────────────────────────────── */

static void ensure_dir(const char *path)
{
    #ifdef _WIN32
        char cmd[512];
        snprintf(cmd, sizeof(cmd), "mkdir \"%s\" 2>nul", path);
        system(cmd);
    #else
        char cmd[512];
        snprintf(cmd, sizeof(cmd), "mkdir -p \"%s\"", path);
        system(cmd);
    #endif
}

static void write_f32(FILE *f, const char *key, f32 val)
{
    fprintf(f, "  \"%s\": %.9g", key, val);
}

static void write_vec3(FILE *f, const char *key, Vec3 v)
{
    fprintf(f, "  \"%s\": [%.9g, %.9g, %.9g]", key, v.x, v.y, v.z);
}

static void write_bool(FILE *f, const char *key, bool val)
{
    fprintf(f, "  \"%s\": %s", key, val ? "true" : "false");
}

static void write_int(FILE *f, const char *key, int val)
{
    fprintf(f, "  \"%s\": %d", key, val);
}

static void write_string(FILE *f, const char *key, const char *val)
{
    fprintf(f, "  \"%s\": \"%s\"", key, val);
}

static void comma(FILE *f, bool first)
{
    if (!first) fprintf(f, ",");
    fprintf(f, "\n");
}

/* ─── Math traces ──────────────────────────────────────────────────────────── */

static void dump_math(void)
{
    FILE *f = fopen(GOLDEN_DIR "/math.json", "w");
    if (!f) { fprintf(stderr, "Failed to open math.json\n"); return; }

    fprintf(f, "{\n");
    fprintf(f, "  \"note\": \"Math function outputs with fixed inputs for deterministic verification\",\n");
    fprintf(f, "  \"SV_STEPSIZE\": %.9g,\n", SV_STEPSIZE);
    bool first = true;

    /* perspective */
    {
        Mat4 m = mat4_perspective(90.0f, 16.0f/9.0f, 0.1f, 1000.0f);
        comma(f, first); first = false;
        fprintf(f, "  \"perspective_90_16_9_0.1_1000\": [");
        for (int i = 0; i < 16; i++) {
            if (i) fprintf(f, ", ");
            fprintf(f, "%.9g", m.m[i]);
        }
        fprintf(f, "]");
    }

    /* look_at */
    {
        Mat4 m = mat4_look_at((Vec3){0,0,5}, (Vec3){0,0,0}, (Vec3){0,1,0});
        comma(f, first); first = false;
        fprintf(f, "  \"look_at_0_0_5_to_0_0_0_up_0_1_0\": [");
        for (int i = 0; i < 16; i++) {
            if (i) fprintf(f, ", ");
            fprintf(f, "%.9g", m.m[i]);
        }
        fprintf(f, "]");
    }

    /* fps_view */
    {
        Mat4 m = mat4_fps_view((Vec3){0,0,0}, 45.0f, 30.0f);
        comma(f, first); first = false;
        fprintf(f, "  \"fps_view_0_0_0_yaw45_pitch30\": [");
        for (int i = 0; i < 16; i++) {
            if (i) fprintf(f, ", ");
            fprintf(f, "%.9g", m.m[i]);
        }
        fprintf(f, "]");
    }

    /* normalize */
    {
        Vec3 v = vec3_norm((Vec3){3.0f, 4.0f, 0.0f});
        comma(f, first); first = false;
        fprintf(f, "  \"normalize_3_4_0\": [%.9g, %.9g, %.9g]", v.x, v.y, v.z);
    }

    /* cross */
    {
        Vec3 v = vec3_cross((Vec3){1,0,0}, (Vec3){0,1,0});
        comma(f, first); first = false;
        fprintf(f, "  \"cross_1_0_0_x_0_1_0\": [%.9g, %.9g, %.9g]", v.x, v.y, v.z);
    }

    fprintf(f, "\n}\n");
    fclose(f);
    printf("Written: %s/math.json\n", GOLDEN_DIR);
}

/* ─── Map traces ───────────────────────────────────────────────────────────── */

static void dump_map(const Map *map)
{
    FILE *f = fopen(GOLDEN_DIR "/map_sala_prueba.json", "w");
    if (!f) { fprintf(stderr, "Failed to open map_sala_prueba.json\n"); return; }

    fprintf(f, "{\n");
    fprintf(f, "  \"note\": \"Map loader output for sala_prueba.json\",\n");
    fprintf(f, "  \"SV_STEPSIZE\": %.9g,\n", SV_STEPSIZE);
    write_string(f, "nombre", map->nombre);
    comma(f, false);
    write_int(f, "version", map->version);
    comma(f, false);
    write_int(f, "vertex_count", map->vertex_count);
    comma(f, false);
    write_int(f, "face_count", map->face_count);
    comma(f, false);
    write_bool(f, "cargado", map->cargado);
    comma(f, false);

    /* bounds */
    Vec3 mins = { FLT_MAX, FLT_MAX, FLT_MAX };
    Vec3 maxs = { -FLT_MAX, -FLT_MAX, -FLT_MAX };
    for (int i = 0; i < map->vertex_count; i++) {
        Vec3 v = { map->vertices[i].pos[0], map->vertices[i].pos[1], map->vertices[i].pos[2] };
        if (v.x < mins.x) mins.x = v.x;
        if (v.y < mins.y) mins.y = v.y;
        if (v.z < mins.z) mins.z = v.z;
        if (v.x > maxs.x) maxs.x = v.x;
        if (v.y > maxs.y) maxs.y = v.y;
        if (v.z > maxs.z) maxs.z = v.z;
    }
    write_vec3(f, "bounds_min", mins);
    comma(f, false);
    write_vec3(f, "bounds_max", maxs);
    comma(f, false);

    /* spawns */
    comma(f, false);
    fprintf(f, "  \"spawns_ct\": [");
    for (int i = 0; i < map->spawn_ct_count; i++) {
        if (i) fprintf(f, ", ");
        fprintf(f, "[%.9g, %.9g, %.9g]", map->spawns_ct[i].pos.x, map->spawns_ct[i].pos.y, map->spawns_ct[i].pos.z);
    }
    fprintf(f, "]");
    comma(f, false);
    fprintf(f, "  \"spawns_t\": [");
    for (int i = 0; i < map->spawn_t_count; i++) {
        if (i) fprintf(f, ", ");
        fprintf(f, "[%.9g, %.9g, %.9g]", map->spawns_t[i].pos.x, map->spawns_t[i].pos.y, map->spawns_t[i].pos.z);
    }
    fprintf(f, "]");
    comma(f, false);

    /* zones */
    if (map->tiene_bomb_site_a) {
        fprintf(f, "  \"bomb_site_a\": {\"mins\": [%.9g, %.9g, %.9g], \"maxs\": [%.9g, %.9g, %.9g]}",
                map->bomb_site_a.mins.x, map->bomb_site_a.mins.y, map->bomb_site_a.mins.z,
                map->bomb_site_a.maxs.x, map->bomb_site_a.maxs.y, map->bomb_site_a.maxs.z);
    } else {
        comma(f, false);
        fprintf(f, "  \"bomb_site_a\": null");
    }
    if (map->tiene_bomb_site_b) {
        comma(f, false);
        fprintf(f, "  \"bomb_site_b\": {\"mins\": [%.9g, %.9g, %.9g], \"maxs\": [%.9g, %.9g, %.9g]}",
                map->bomb_site_b.mins.x, map->bomb_site_b.mins.y, map->bomb_site_b.mins.z,
                map->bomb_site_b.maxs.x, map->bomb_site_b.maxs.y, map->bomb_site_b.maxs.z);
    }
    if (map->tiene_buy_zone_ct) {
        comma(f, false);
        fprintf(f, "  \"buy_zone_ct\": {\"mins\": [%.9g, %.9g, %.9g], \"maxs\": [%.9g, %.9g, %.9g]}",
                map->buy_zone_ct.mins.x, map->buy_zone_ct.mins.y, map->buy_zone_ct.mins.z,
                map->buy_zone_ct.maxs.x, map->buy_zone_ct.maxs.y, map->buy_zone_ct.maxs.z);
    }
    if (map->tiene_buy_zone_t) {
        comma(f, false);
        fprintf(f, "  \"buy_zone_t\": {\"mins\": [%.9g, %.9g, %.9g], \"maxs\": [%.9g, %.9g, %.9g]}",
                map->buy_zone_t.mins.x, map->buy_zone_t.mins.y, map->buy_zone_t.mins.z,
                map->buy_zone_t.maxs.x, map->buy_zone_t.maxs.y, map->buy_zone_t.maxs.z);
    }
    comma(f, false);

    /* waypoints */
    fprintf(f, "  \"waypoints\": [");
    for (int i = 0; i < map->waypoints.count; i++) {
        if (i) fprintf(f, ", ");
        const WaypointNode *n = &map->waypoints.nodes[i];
        fprintf(f, "{\"pos\": [%.9g, %.9g, %.9g], \"conn\": [", n->pos.x, n->pos.y, n->pos.z);
        for (int j = 0; j < n->conn_count; j++) {
            if (j) fprintf(f, ", ");
            fprintf(f, "%d", n->conn[j]);
        }
        fprintf(f, "]}");
    }
    fprintf(f, "]");

    fprintf(f, "\n}\n");
    fclose(f);
    printf("Written: %s/map_sala_prueba.json\n", GOLDEN_DIR);
}

/* ─── A* traces ────────────────────────────────────────────────────────────── */

static void dump_astar(const Map *map)
{
    FILE *f = fopen(GOLDEN_DIR "/astar.json", "w");
    if (!f) { fprintf(stderr, "Failed to open astar.json\n"); return; }

    fprintf(f, "{\n");
    fprintf(f, "  \"note\": \"A* paths for every ordered pair of waypoints\",\n");
    fprintf(f, "  \"SV_STEPSIZE\": %.9g,\n", SV_STEPSIZE);
    fprintf(f, "  \"paths\": [\n");

    bool first_pair = true;
    for (int from = 0; from < map->waypoints.count; from++) {
        for (int to = 0; to < map->waypoints.count; to++) {
            int path[WP_MAX_NODES];
            int len = wp_buscar_camino(&map->waypoints, from, to, path, WP_MAX_NODES);

            if (!first_pair) fprintf(f, ",\n");
            first_pair = false;

            fprintf(f, "    {\"from\": %d, \"to\": %d, \"path\": [", from, to);
            for (int i = 0; i < len; i++) {
                if (i) fprintf(f, ", ");
                fprintf(f, "%d", path[i]);
            }
            fprintf(f, "], \"length\": %d}", len);
        }
    }

    fprintf(f, "\n  ]\n}\n");
    fclose(f);
    printf("Written: %s/astar.json\n", GOLDEN_DIR);
}

/* ─── Collision traces ─────────────────────────────────────────────────────── */

static void dump_collision(const Map *map)
{
    FILE *f = fopen(GOLDEN_DIR "/collision.json", "w");
    if (!f) { fprintf(stderr, "Failed to open collision.json\n"); return; }

    fprintf(f, "{\n");
    fprintf(f, "  \"note\": \"Collision queries: floor hits, wall-block, step-up\",\n");
    fprintf(f, "  \"SV_STEPSIZE\": %.9g,\n", SV_STEPSIZE);
    bool first = true;

    /* Floor hits on a grid */
    comma(f, first); first = false;
    fprintf(f, "  \"floor_grid\": [");
    bool first_hit = true;
    for (f32 x = -200; x <= 200; x += 50) {
        for (f32 z = -200; z <= 200; z += 50) {
            FloorHit fh = collision_detectar_suelo(map, (Vec3){x, 100, z}, 72.0f);
            if (!first_hit) fprintf(f, ", ");
            first_hit = false;
            fprintf(f, "{\"pos\": [%.9g, %.9g, %.9g], \"hit\": %s, \"y\": %.9g, \"normal\": [%.9g, %.9g, %.9g]}",
                    x, 100.0f, z, fh.hit ? "true" : "false", fh.y,
                    fh.normal.x, fh.normal.y, fh.normal.z);
        }
    }
    fprintf(f, "]");

    /* Wall-block results for scripted position/velocity pairs */
    comma(f, first); first = false;
    fprintf(f, "  \"wall_block\": [");
    struct { Vec3 pos; Vec3 vel; f32 crouch_h; } wall_cases[] = {
        { {0,0,0}, {250,0,0}, 72.0f },
        { {240,0,0}, {250,0,0}, 72.0f },
        { {0,0,-240}, {250,0,0}, 72.0f },
        { {0,0,240}, {-250,0,0}, 72.0f },
        { {-240,0,0}, {0,0,250}, 72.0f },
        { {0,0,0}, {250,0,0}, 36.0f },
    };
    bool first_wall = true;
    for (size_t i = 0; i < sizeof(wall_cases)/sizeof(wall_cases[0]); i++) {
        Vec3 pos = wall_cases[i].pos;
        Vec3 vel = wall_cases[i].vel;
        bool blocked = collision_bloquear_pared(map, &pos, &vel, TICK_DT, wall_cases[i].crouch_h);
        if (!first_wall) fprintf(f, ", ");
        first_wall = false;
        fprintf(f, "{\"pos_in\": [%.9g, %.9g, %.9g], \"vel_in\": [%.9g, %.9g, %.9g], \"crouch_h\": %.9g, \"blocked\": %s, \"pos_out\": [%.9g, %.9g, %.9g], \"vel_out\": [%.9g, %.9g, %.9g]}",
                wall_cases[i].pos.x, wall_cases[i].pos.y, wall_cases[i].pos.z,
                wall_cases[i].vel.x, wall_cases[i].vel.y, wall_cases[i].vel.z,
                wall_cases[i].crouch_h, blocked ? "true" : "false",
                pos.x, pos.y, pos.z, vel.x, vel.y, vel.z);
    }
    fprintf(f, "]");

    /* Step-up results */
    comma(f, first); first = false;
    fprintf(f, "  \"step_up\": [");
    struct { Vec3 pos; Vec3 wish; bool en_suelo; f32 crouch_h; } step_cases[] = {
        { {68, 0, 0}, {1,0,0}, true, 72.0f },   /* step onto 16u box */
        { {68, 0, 0}, {1,0,0}, true, 36.0f },   /* crouched step onto 16u box */
        { {-100, 0, 0}, {-1,0,0}, true, 72.0f }, /* step onto 32u box (if SV_STEPSIZE>=32) */
        { {0, 0, 0}, {1,0,0}, false, 72.0f },   /* airborne - no step-up */
    };
    bool first_step = true;
    for (size_t i = 0; i < sizeof(step_cases)/sizeof(step_cases[0]); i++) {
        Vec3 pos = step_cases[i].pos;
        bool result = collision_intentar_step_up(map, &pos, &step_cases[i].wish,
                                                  step_cases[i].en_suelo, step_cases[i].crouch_h);
        if (!first_step) fprintf(f, ", ");
        first_step = false;
        fprintf(f, "{\"pos_in\": [%.9g, %.9g, %.9g], \"wish\": [%.9g, %.9g, %.9g], \"en_suelo\": %s, \"crouch_h\": %.9g, \"stepped\": %s, \"pos_out\": [%.9g, %.9g, %.9g]}",
                step_cases[i].pos.x, step_cases[i].pos.y, step_cases[i].pos.z,
                step_cases[i].wish.x, step_cases[i].wish.y, step_cases[i].wish.z,
                step_cases[i].en_suelo ? "true" : "false",
                step_cases[i].crouch_h, result ? "true" : "false",
                pos.x, pos.y, pos.z);
    }
    fprintf(f, "]");

    fprintf(f, "\n}\n");
    fclose(f);
    printf("Written: %s/collision.json\n", GOLDEN_DIR);
}

/* ─── Physics traces ───────────────────────────────────────────────────────── */

typedef struct {
    const char *name;
    Vec3 start_pos;
    PhysInput input;
    int ticks;
} PhysicsCase;

static void run_physics_case(const Map *map, const PhysicsCase *c, const char *out_dir, const char *suffix)
{
    char filename[256];
    snprintf(filename, sizeof(filename), "%s/physics_%s_%s.json", out_dir, suffix, c->name);
    FILE *f = fopen(filename, "w");
    if (!f) { fprintf(stderr, "Failed to open %s\n", filename); return; }

    PhysPlayer p;
    phys_player_init(&p, c->start_pos);
    p.en_suelo = true;

    fprintf(f, "{\n");
    fprintf(f, "  \"name\": \"%s\",\n", c->name);
    fprintf(f, "  \"SV_STEPSIZE\": %.9g,\n", SV_STEPSIZE);
    fprintf(f, "  \"start_pos\": [%.9g, %.9g, %.9g],\n", c->start_pos.x, c->start_pos.y, c->start_pos.z);
    fprintf(f, "  \"input\": {\"wish_dir\": [%.9g, %.9g, %.9g], \"saltar\": %s, \"saltar_held\": %s, \"agacharse\": %s, \"caminar\": %s},\n",
            c->input.wish_dir.x, c->input.wish_dir.y, c->input.wish_dir.z,
            c->input.saltar ? "true" : "false",
            c->input.saltar_held ? "true" : "false",
            c->input.agacharse ? "true" : "false",
            c->input.caminar ? "true" : "false");
    fprintf(f, "  \"ticks\": [\n");

    for (int i = 0; i < c->ticks; i++) {
        phys_tick(&p, c->input, map, TICK_DT);
        if (i > 0) fprintf(f, ",\n");
        fprintf(f, "    {\"tick\": %d, \"pos\": [%.9g, %.9g, %.9g], \"vel\": [%.9g, %.9g, %.9g], "
                "\"en_suelo\": %s, \"agachado\": %s, \"crouch_height\": %.9g, "
                "\"ticks_en_suelo\": %u, \"coyote_ticks\": %u, \"jump_buffer_ticks\": %u}",
                i,
                p.pos.x, p.pos.y, p.pos.z,
                p.vel.x, p.vel.y, p.vel.z,
                p.en_suelo ? "true" : "false",
                p.agachado ? "true" : "false",
                p.crouch_height,
                p.ticks_en_suelo, p.coyote_ticks, p.jump_buffer_ticks);
    }
    fprintf(f, "\n  ]\n}\n");
    fclose(f);
    printf("Written: %s\n", filename);
}

static void dump_physics(const Map *map, const char *out_dir, const char *suffix)
{
    ensure_dir(out_dir);

    PhysicsCase cases[] = {
        { "straight_east_wall", {0,0,0}, {{0,0,-1},0,0,0,0}, 256 },
        { "diagonal_corner", {0,0,0}, {{0.70710677f,0,-0.70710677f},0,0,0,0}, 256 },
        { "grazing_north_wall", {0,0,-240}, {{0.9659f,0,-0.2588f},0,0,0,0}, 256 },
        { "ramp_up_down", {170,0,0}, {{1,0,0},0,0,0,0}, 256 },
        { "step_16u_box", {0,0,0}, {{1,0,0},0,0,0,0}, 320 },
        { "step_32u_box", {-100,0,0}, {{-1,0,0},0,0,0,0}, 320 },
        { "bhop_chain_8", {0,0,0}, {{1,0,0},1,1,0,0}, 512 },
        { "coyote_jump", {0,0,0}, {{1,0,0},1,1,0,0}, 120 },
        { "jump_buffer_landing", {0,100,0}, {{0,0,0},1,1,0,0}, 120 },
        { "jump_cut", {0,0,0}, {{0,0,0},1,0,0,0}, 80 },
        { "crouch_transition", {0,0,0}, {{0,0,0},0,0,1,0}, 120 },
        { "crouch_under_low_ceiling", {0,0,0}, {{0,0,0},0,0,1,0}, 120 },
        { "crouched_walk_into_wall", {0,0,-240}, {{0.9659f,0,-0.2588f},0,0,1,0}, 256 },
        { "crouched_step_up", {68,0,0}, {{1,0,0},0,0,1,0}, 320 },
    };

    for (size_t i = 0; i < sizeof(cases)/sizeof(cases[0]); i++) {
        run_physics_case(map, &cases[i], out_dir, suffix);
    }
}

/* ─── Main ─────────────────────────────────────────────────────────────────── */

int main(void)
{
    ensure_dir(GOLDEN_DIR);
    ensure_dir(PHYSICS_DIR_18);
    ensure_dir(PHYSICS_DIR_32);

    /* Load map - try repo root first, then relative to build dir */
    Map map;
    char map_path[256];
    const char *candidates[] = {
        "assets/maps/sala_prueba.json",
        "../assets/maps/sala_prueba.json",
        "../../assets/maps/sala_prueba.json"
    };
    bool loaded = false;
    for (size_t i = 0; i < sizeof(candidates)/sizeof(candidates[0]); i++) {
        if (map_cargar(&map, candidates[i])) {
            loaded = true;
            snprintf(map_path, sizeof(map_path), "%s", candidates[i]);
            break;
        }
    }
    if (!loaded) {
        fprintf(stderr, "Failed to load map from any candidate path\n");
        return 1;
    }
    printf("Map loaded: %s (%d verts, %d faces, %d waypoints)\n",
           map.nombre, map.vertex_count, map.face_count, map.waypoints.count);

    /* Generate traces */
    dump_math();
    dump_map(&map);
    dump_astar(&map);
    dump_collision(&map);

    /* Physics traces depend on SV_STEPSIZE which is a compile-time define */
    char suffix[32];
    snprintf(suffix, sizeof(suffix), "step%.0f", SV_STEPSIZE);
    dump_physics(&map, (SV_STEPSIZE == 18.0f) ? PHYSICS_DIR_18 : PHYSICS_DIR_32, suffix);

    map_liberar(&map);
    printf("\nGolden trace generation complete.\n");
    return 0;
}
