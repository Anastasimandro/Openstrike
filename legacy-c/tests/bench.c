// Copyright (c) 2026 OpenStrike Project
// bench.c is part of OpenStrike.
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

/* H-13 benchmark of the frozen C reference (task `M-9b`).
 *
 * It measures exactly the work `openstrike --bench` measures on the Rust side:
 *
 *   - 10,000 ticks of the real per-tick path (`update` of main.c: yaw/pitch,
 *     wish direction, `phys_tick`, jump-edge consumption, camera position),
 *   - 3,840 frames (60 s at 64 Hz) of the accumulator loop of main.c, one tick
 *     per frame, with the same per-frame sequence.
 *
 * The renderer, SDL and the window are excluded on both sides (`D-48`): H-13
 * compares the CPU loop, and GPU frame pacing stays with `V-12`.
 *
 * Built with -O2 against the frozen sources, which are compiled here but never
 * edited. Print SV_STEPSIZE so the table can state which value was used.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <float.h>

#include "types.h"
#include "renderer/math.h"
#include "map/map.h"
#include "physics/pmove.h"
#include "physics/collision.h"

/* Same constants as main.c. */
#define TICK_MS 15.625
#define TICK_DT (1.0f / 64.0f)
#define SENSIBILIDAD 0.15f
#define PITCH_MAX 89.0f
#define MAX_FRAME_MS 250.0

/* Same workload as the Rust bench. */
#define BENCH_TICKS 10000
#define BENCH_FRAMES 3840 /* 60 s at 64 Hz */
#define WARMUP_TICKS 500

/* ─── Clock ────────────────────────────────────────────────────────────────── */

#if defined(_WIN32)
#include <windows.h>
static double ahora_segundos(void)
{
    LARGE_INTEGER frecuencia;
    LARGE_INTEGER contador;
    QueryPerformanceFrequency(&frecuencia);
    QueryPerformanceCounter(&contador);
    return (double)contador.QuadPart / (double)frecuencia.QuadPart;
}
#else
#include <time.h>
static double ahora_segundos(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec * 1e-9;
}
#endif

/* Eye height of the last tick; read at the end so it is never optimised away. */
static f32 g_view_y;

/* ─── Input and camera of the benchmark ────────────────────────────────────── */

typedef struct {
    bool adelante;
    bool atras;
    bool izquierda;
    bool derecha;
    bool agacharse;
    bool caminar;
    bool saltar;
    bool saltar_held;
    f32 mouse_dx;
    f32 mouse_dy;
} BenchInput;

typedef struct {
    f32 yaw;
    f32 pitch;
} BenchCamara;

/* One tick: the body of `update(dt)` in main.c, without the renderer call. */
static void update(PhysPlayer *player, BenchInput *in, BenchCamara *cam,
                   const Map *map, f32 dt)
{
    /* Camara: the mouse delta of this tick, then it is consumed. */
    cam->yaw += in->mouse_dx * SENSIBILIDAD;
    cam->pitch -= in->mouse_dy * SENSIBILIDAD;
    if (cam->pitch > PITCH_MAX) { cam->pitch = PITCH_MAX; }
    if (cam->pitch < -PITCH_MAX) { cam->pitch = -PITCH_MAX; }
    in->mouse_dx = 0.0f;
    in->mouse_dy = 0.0f;

    /* Direccion deseada en el plano XZ (yaw=0 -> -Z). */
    f32 yaw_rad = cam->yaw * (3.14159265f / 180.0f);
    Vec3 forward = { sinf(yaw_rad), 0.0f, -cosf(yaw_rad) };
    Vec3 right = { cosf(yaw_rad), 0.0f, sinf(yaw_rad) };

    Vec3 wish = { 0.0f, 0.0f, 0.0f };
    if (in->adelante) { wish = vec3_add(wish, forward); }
    if (in->atras) { wish = vec3_sub(wish, forward); }
    if (in->derecha) { wish = vec3_add(wish, right); }
    if (in->izquierda) { wish = vec3_sub(wish, right); }

    f32 wish_len = vec3_len(wish);
    if (wish_len > 0.001f) { wish = vec3_scale(wish, 1.0f / wish_len); }

    PhysInput phys_input;
    phys_input.wish_dir = wish;
    phys_input.saltar = in->saltar;
    phys_input.saltar_held = in->saltar_held;
    phys_input.agacharse = in->agacharse;
    phys_input.caminar = in->caminar;

    phys_tick(player, phys_input, map, dt);

    /* Consumo del salto: un segundo tick del mismo frame no salta. */
    in->saltar = false;

    /* Posicion de la camara (renderer_set_camera queda fuera del banco). */
    g_view_y = player->pos.y + phys_view_height(player);
}

/* ─── Main ─────────────────────────────────────────────────────────────────── */

static bool cargar_mapa(Map *map, int argc, char **argv)
{
    const char *candidates[4];
    int count = 0;
    if (argc > 1) {
        if (map_cargar(map, argv[1])) { return true; }
        fprintf(stderr, "Failed to load map '%s'\n", argv[1]);
        return false;
    }
    candidates[count++] = "assets/maps/sala_prueba.json";
    candidates[count++] = "../assets/maps/sala_prueba.json";
    candidates[count++] = "../../assets/maps/sala_prueba.json";
    for (int i = 0; i < count; i++) {
        if (map_cargar(map, candidates[i])) { return true; }
    }
    return false;
}

/* `Map` is far larger than the default stack of a Windows thread, so it lives
 * in static storage (as `golden_dump` relies on for its own local). */
static Map map;
static PhysPlayer player;

int main(int argc, char **argv)
{
    /* Unbuffered: a crash must not swallow the lines already printed. */
    setvbuf(stdout, NULL, _IONBF, 0);

    if (!cargar_mapa(&map, argc, argv)) {
        fprintf(stderr, "Failed to load the test room from any candidate path\n");
        return 1;
    }

    phys_player_init(&player, map.spawns_ct[0].pos);
    player.en_suelo = true;
    printf("bench: player spawn (%.9g, %.9g, %.9g)\n",
           player.pos.x, player.pos.y, player.pos.z);

    BenchInput in;
    memset(&in, 0, sizeof(in));
    in.adelante = true;

    BenchCamara cam;
    cam.yaw = 0.0f;
    cam.pitch = 0.0f;

    printf("bench: map '%s' (SV_STEPSIZE=%.9g)\n", map.nombre, (double)SV_STEPSIZE);

    /* Warm-up: page faults, first-touch of the broadphase scratch. */
    for (int i = 0; i < WARMUP_TICKS; i++) {
        in.mouse_dx = 1.0f;
        update(&player, &in, &cam, &map, TICK_DT);
    }

    /* 10,000 ticks. */
    double t0 = ahora_segundos();
    for (int i = 0; i < BENCH_TICKS; i++) {
        in.mouse_dx = 1.0f;
        update(&player, &in, &cam, &map, TICK_DT);
    }
    double t1 = ahora_segundos();
    double tick_ms = (t1 - t0) * 1e3;
    double tick_us = tick_ms * 1e3 / (double)BENCH_TICKS;
    printf("bench ticks: %d ticks in %.3f ms (%.3f us/tick)\n",
           BENCH_TICKS, tick_ms, tick_us);

    /* 3,840 frames of the accumulator loop, one tick per frame. */
    f64 accumulator = 0.0;
    t0 = ahora_segundos();
    for (int frame = 0; frame < BENCH_FRAMES; frame++) {
        f64 frame_ms = TICK_MS;
        if (frame_ms > MAX_FRAME_MS) { frame_ms = MAX_FRAME_MS; }
        accumulator += frame_ms;
        while (accumulator >= TICK_MS) {
            in.mouse_dx = 1.0f;
            update(&player, &in, &cam, &map, (f32)(TICK_MS / 1000.0));
            accumulator -= TICK_MS;
        }
    }
    t1 = ahora_segundos();
    double frame_ms_total = (t1 - t0) * 1e3;
    double frame_us = frame_ms_total * 1e3 / (double)BENCH_FRAMES;
    printf("bench frames: %d frames in %.3f ms (%.3f us/frame, %.4f ms/frame)\n",
           BENCH_FRAMES, frame_ms_total, frame_us, frame_us / 1e3);

    printf("bench final: pos (%.9g, %.9g, %.9g) yaw %.9g view_y %.9g\n",
           player.pos.x, player.pos.y, player.pos.z, cam.yaw, g_view_y);

    map_liberar(&map);
    return 0;
}
