// Copyright (c) 2026 OpenStrike Project
// main.c is part of OpenStrike.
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

#include <SDL2/SDL.h>
#include <SDL2/SDL_opengl.h>
#include <math.h>
#include <stdio.h>
#include "types.h"
#include "renderer/renderer.h"
#include "renderer/textures.h"
#include "physics/pmove.h"
#include "physics/phys_log.h"
#include "map/map.h"
#include "map/map_zones.h"
#include "audio/audio.h"

/* ── Constantes ───────────────────────────────────────────────────────────── */
#define TICK_RATE   64
#define TICK_MS     (1000.0 / TICK_RATE)   /* 15.625 ms */
#define SENSIBILIDAD  0.15f
#define PITCH_MAX     89.0f

/* ── Structs locales ──────────────────────────────────────────────────────── */

typedef struct {
    bool adelante, atras, izquierda, derecha;
    bool saltar;         /* flanco de subida (pulso) */
    bool saltar_held;    /* tecla mantenida (para variable jump height) */
    bool agacharse, caminar;
    f32  mouse_dx, mouse_dy;
} InputState;

typedef struct {
    f32 yaw;    /* grados, 0 = mirando -Z */
    f32 pitch;  /* grados, +90 = arriba, -90 = abajo */
} Camera;

/* ── Variables globales ───────────────────────────────────────────────────── */

static SDL_Window   *g_window  = NULL;
static SDL_GLContext g_gl_ctx  = NULL;
static bool          g_running = false;
static InputState    g_input   = {0};
static Camera        g_camara  = {0};
static PhysPlayer    g_player;
static Map           g_map;                     /* ~2.3 MB en BSS             */
static bool          g_espacio_anterior = false; /* flanco de subida de SPACE */

/* ── Funciones ────────────────────────────────────────────────────────────── */

static int init(void)
{
    if (SDL_Init(SDL_INIT_VIDEO | SDL_INIT_EVENTS | SDL_INIT_AUDIO) != 0) {
        fprintf(stderr, "SDL_Init: %s\n", SDL_GetError());
        return 0;
    }

    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 2);
    SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 1);
    SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
    SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);

    g_window = SDL_CreateWindow(
        "OpenStrike",
        SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
        1280, 720,
        SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN
    );
    if (!g_window) {
        fprintf(stderr, "SDL_CreateWindow: %s\n", SDL_GetError());
        return 0;
    }

    g_gl_ctx = SDL_GL_CreateContext(g_window);
    if (!g_gl_ctx) {
        fprintf(stderr, "SDL_GL_CreateContext: %s\n", SDL_GetError());
        return 0;
    }

    SDL_GL_SetSwapInterval(1);

    glViewport(0, 0, 1280, 720);
    glClearColor(0.0f, 0.0f, 0.0f, 1.0f);
    glEnable(GL_DEPTH_TEST);
    glEnable(GL_CULL_FACE);
    glCullFace(GL_BACK);

    if (!renderer_init()) {
        fprintf(stderr, "renderer_init failed\n");
        return 0;
    }

    /* Inicializar gestor de texturas (requiere contexto GL activo) */
    if (!texturas_init()) {
        fprintf(stderr, "texturas_init failed\n");
        return 0;
    }

    char ruta_mapa[256];
    snprintf(ruta_mapa, sizeof(ruta_mapa), "%s/maps/sala_prueba.json", ASSETS_ROOT);
    if (!map_cargar(&g_map, ruta_mapa)) {
        fprintf(stderr, "map_cargar failed: %s\n", ruta_mapa);
        return 0;
    }

    if (!renderer_cargar_mapa(&g_map)) {
        fprintf(stderr, "renderer_cargar_mapa failed\n");
        return 0;
    }

    /* Cargar texturas del mapa */
    char ruta_texturas[256];
    snprintf(ruta_texturas, sizeof(ruta_texturas), "%s/textures/", ASSETS_ROOT);
    if (!texturas_cargar_mapa(&g_map, ruta_texturas)) {
        fprintf(stderr, "texturas_cargar_mapa failed\n");
        return 0;
    }

    /* Inicializar audio (Sistema 6a) */
    if (!audio_init()) {
        fprintf(stderr, "audio_init failed\n");
        return 0;
    }

    /* Cargar y reproducir un WAV de prueba */
    char ruta_sound[256];
    snprintf(ruta_sound, sizeof(ruta_sound), "%s/sounds/test.wav", ASSETS_ROOT);
    void *test_wav = audio_cargar_wav(ruta_sound);
    if (test_wav) {
        audio_reproducir(test_wav);
        audio_liberar_chunk(test_wav);
    } else {
        fprintf(stderr, "Aviso: no se pudo cargar assets/sounds/test.wav (el juego continúa)\n");
    }

    phys_player_init(&g_player, (Vec3){ 0.0f, 0.0f, 0.0f });
    g_player.en_suelo = true;

    /* Inicializar sistema de logs de física (desactivado por defecto, pulsar F1 para activar) */
    phys_log_init(PHYS_LOG_EVENTS, "physics_log.txt");
    printf("[main] Physics logging initialized. Press F1 to toggle VERBOSE mode.\n");

    SDL_SetRelativeMouseMode(SDL_TRUE);

    g_running = true;
    return 1;
}

static void process_events(void)
{
    SDL_Event ev;
    while (SDL_PollEvent(&ev)) {
        switch (ev.type) {
            case SDL_QUIT:
                g_running = false;
                break;
            case SDL_KEYDOWN:
                if (ev.key.keysym.sym == SDLK_ESCAPE) {
                    g_running = false;
                } else if (ev.key.keysym.sym == SDLK_F1) {
                    phys_log_toggle_verbose();
                    printf("[main] Physics log level: %s\n",
                           phys_log_level_name(g_phys_log_level));
                }
                break;
            case SDL_MOUSEMOTION:
                g_input.mouse_dx += (f32)ev.motion.xrel;
                g_input.mouse_dy += (f32)ev.motion.yrel;
                break;
            default:
                break;
        }
    }

    const Uint8 *keys = SDL_GetKeyboardState(NULL);
    g_input.adelante  = (bool)keys[SDL_SCANCODE_W];
    g_input.atras     = (bool)keys[SDL_SCANCODE_S];
    g_input.izquierda = (bool)keys[SDL_SCANCODE_A];
    g_input.derecha   = (bool)keys[SDL_SCANCODE_D];
    g_input.agacharse = (bool)keys[SDL_SCANCODE_LCTRL];
    g_input.caminar   = (bool)keys[SDL_SCANCODE_LSHIFT];

    /* Flanco de subida de SPACE: saltar solo en el tick que se pulsa */
    bool espacio_ahora  = (bool)keys[SDL_SCANCODE_SPACE];
    g_input.saltar      = espacio_ahora && !g_espacio_anterior;
    g_input.saltar_held = espacio_ahora;   /* tecla mantenida para jump cut */
    g_espacio_anterior  = espacio_ahora;
}

static void update(f32 dt)
{
    /* Cámara */
    g_camara.yaw   += g_input.mouse_dx * SENSIBILIDAD;
    g_camara.pitch -= g_input.mouse_dy * SENSIBILIDAD;
    if (g_camara.pitch >  PITCH_MAX) { g_camara.pitch =  PITCH_MAX; }
    if (g_camara.pitch < -PITCH_MAX) { g_camara.pitch = -PITCH_MAX; }
    g_input.mouse_dx = 0.0f;
    g_input.mouse_dy = 0.0f;

    /* Dirección deseada en el plano XZ (yaw=0 → -Z) */
    f32  yaw_rad = g_camara.yaw * (3.14159265f / 180.0f);
    Vec3 forward = { sinf(yaw_rad), 0.0f, -cosf(yaw_rad) };
    Vec3 right   = { cosf(yaw_rad), 0.0f,  sinf(yaw_rad) };

    Vec3 wish = { 0.0f, 0.0f, 0.0f };
    if (g_input.adelante)  { wish = vec3_add(wish, forward); }
    if (g_input.atras)     { wish = vec3_sub(wish, forward); }
    if (g_input.derecha)   { wish = vec3_add(wish, right);   }
    if (g_input.izquierda) { wish = vec3_sub(wish, right);   }

    f32 wish_len = vec3_len(wish);
    if (wish_len > 0.001f) { wish = vec3_scale(wish, 1.0f / wish_len); }

    PhysInput phys_input;
    phys_input.wish_dir    = wish;
    phys_input.saltar      = g_input.saltar;
    phys_input.saltar_held = g_input.saltar_held;
    phys_input.agacharse   = g_input.agacharse;
    phys_input.caminar     = g_input.caminar;

    /* Tick de física con detección de suelo real */
    phys_tick(&g_player, phys_input, &g_map, dt);

    /* Consumo del salto — evita doble salto si el accumulator hace 2 ticks */
    g_input.saltar = false;

    /* Posición de la cámara */
    f32 view_y = g_player.pos.y + phys_view_height(&g_player);
    renderer_set_camera(g_player.pos.x, view_y, g_player.pos.z,
                        g_camara.yaw, g_camara.pitch);
}

static void render(f32 alpha)
{
    renderer_draw_frame(alpha);
    SDL_GL_SwapWindow(g_window);
}

int main(int argc, char *argv[])
{
    (void)argc; (void)argv;

    if (!init()) { return 1; }

    Uint64 last_time   = SDL_GetTicks64();
    f64    accumulator = 0.0;

    while (g_running) {
        process_events();

        Uint64 now      = SDL_GetTicks64();
        f64    frame_ms = (f64)(now - last_time);
        last_time       = now;

        /* Clampear frame_ms para evitar spiral of death (ej. tras un breakpoint) */
        if (frame_ms > 250.0) { frame_ms = 250.0; }
        accumulator += frame_ms;

        while (accumulator >= TICK_MS) {
            update((f32)(TICK_MS / 1000.0));
            accumulator -= TICK_MS;
        }

        render((f32)(accumulator / TICK_MS));
    }

    phys_log_shutdown();
    audio_shutdown();
    texturas_shutdown();
    renderer_shutdown();
    SDL_GL_DeleteContext(g_gl_ctx);
    SDL_DestroyWindow(g_window);
    SDL_Quit();

    return 0;
}