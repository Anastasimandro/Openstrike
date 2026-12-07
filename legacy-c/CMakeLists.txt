cmake_minimum_required(VERSION 3.16)
project(openstrike C)

set(CMAKE_C_STANDARD 99)
set(CMAKE_C_STANDARD_REQUIRED ON)

# ---- Fuentes -------------------------------------------------------------
# Sistema 1: solo main.c y stb_image.c
# Sistemas futuros se anaden aqui (ENet, pmove, etc.)
file(GLOB_RECURSE GAME_SOURCES src/*.c)
list(APPEND GAME_SOURCES csrc/stb_image.c)

add_executable(openstrike ${GAME_SOURCES})

# SDL_MAIN_HANDLED: nuestro propio int main() en todas las plataformas
target_compile_definitions(openstrike PRIVATE SDL_MAIN_HANDLED)

target_include_directories(openstrike PRIVATE
    csrc
    src
)

# ---- Flags de compilacion ------------------------------------------------
target_compile_options(openstrike PRIVATE -Wall -Wextra)

if(CMAKE_BUILD_TYPE STREQUAL "Debug")
    target_compile_options(openstrike PRIVATE -fsanitize=address -g)
    target_link_options(openstrike PRIVATE -fsanitize=address)
endif()

# ---- SV_STEPSIZE override (compile-time) ---------------------------------
# Default 32.0f matches the current code; can be overridden with -DSV_STEPSIZE=18.0f
if(NOT DEFINED SV_STEPSIZE)
    set(SV_STEPSIZE 32.0f)
endif()
target_compile_definitions(openstrike PRIVATE SV_STEPSIZE=${SV_STEPSIZE})

# ---- Plataforma ----------------------------------------------------------
if(WIN32)
    target_link_options(openstrike PRIVATE -mwindows)
    target_include_directories(openstrike PRIVATE
        ${CMAKE_SOURCE_DIR}/../deps/windows/SDL2/x86_64-w64-mingw32/include
        ${CMAKE_SOURCE_DIR}/../deps/windows/SDL2/x86_64-w64-mingw32/include/SDL2
        ${CMAKE_SOURCE_DIR}/../deps/windows/SDL2_mixer/x86_64-w64-mingw32/include
    )
    target_link_directories(openstrike PRIVATE
        ${CMAKE_SOURCE_DIR}/../deps/windows/SDL2/x86_64-w64-mingw32/lib
        ${CMAKE_SOURCE_DIR}/../deps/windows/SDL2_mixer/x86_64-w64-mingw32/lib
    )
    target_link_libraries(openstrike
        SDL2 SDL2_mixer opengl32
        gdi32 setupapi ole32 oleaut32 imm32 version
        ws2_32 winmm
    )
else()
    find_package(SDL2 REQUIRED)
    find_package(SDL2_mixer REQUIRED)
    target_include_directories(openstrike PRIVATE ${SDL2_INCLUDE_DIRS} ${SDL2_MIXER_INCLUDE_DIRS})
    # SDL2_MIXER_LIBRARIES may be empty; SDL2_MIXER_LIBRARY (singular) is common
    if(SDL2_MIXER_LIBRARIES)
        target_link_libraries(openstrike ${SDL2_LIBRARIES} ${SDL2_MIXER_LIBRARIES} GL m)
    elseif(SDL2_MIXER_LIBRARY)
        target_link_libraries(openstrike ${SDL2_LIBRARIES} ${SDL2_MIXER_LIBRARY} GL m)
    else()
        target_link_libraries(openstrike ${SDL2_LIBRARIES} SDL2_mixer GL m)
    endif()
endif()

# ---- Rutas de assets (relativas a la raíz del repo) ----------------------
# Se usan en el código para cargar mapas y texturas desde la raíz del repo.
target_compile_definitions(openstrike PRIVATE
    ASSETS_ROOT="${CMAKE_SOURCE_DIR}/../assets"
)

# ---- Golden dump target (console, no SDL) ---------------------------------
# Sources shared with physics_test but without renderer/audio/main
set(GOLDEN_SOURCES
    src/physics/pmove.c
    src/physics/collision.c
    src/physics/broadphase.c
    src/physics/phys_log.c
    src/map/map_load.c
    src/map/map_zones.c
    src/map/waypoints.c
    src/renderer/math.h
    src/types.h
    tests/golden_dump.c
)

add_executable(golden_dump tests/golden_dump.c
    src/physics/pmove.c
    src/physics/collision.c
    src/physics/broadphase.c
    src/physics/phys_log.c
    src/map/map_load.c
    src/map/map_zones.c
    src/map/waypoints.c
    csrc/stb_image.c
)

target_include_directories(golden_dump PRIVATE
    csrc
    src
)

target_compile_definitions(golden_dump PRIVATE
    SV_STEPSIZE=${SV_STEPSIZE}
    ASSETS_ROOT="${CMAKE_SOURCE_DIR}/../assets"
)

target_compile_options(golden_dump PRIVATE -Wall -Wextra -O0)

if(WIN32)
    target_link_libraries(golden_dump m)
else()
    target_link_libraries(golden_dump m)
endif()

# ---- Physics test target (console, no SDL) ---------------------------------
# Mirrors the old gcc command in build.yml
add_executable(physics_test tests/physics_test.c
    src/physics/pmove.c
    src/physics/collision.c
    src/physics/broadphase.c
    src/physics/phys_log.c
    src/map/map_load.c
    src/map/map_zones.c
    src/map/waypoints.c
)

target_include_directories(physics_test PRIVATE
    csrc
    src
)

target_compile_definitions(physics_test PRIVATE
    SV_STEPSIZE=${SV_STEPSIZE}
    ASSETS_ROOT="${CMAKE_SOURCE_DIR}/../assets"
)

target_compile_options(physics_test PRIVATE -Wall -Wextra -O2)

if(WIN32)
    target_link_libraries(physics_test m)
else()
    target_link_libraries(physics_test m)
endif()

# ---- H-13 benchmark target (console, no SDL) -------------------------------
# Task M-9b: times the same workload as `openstrike --bench` on the Rust side.
# The frozen sources are compiled read-only here; no .c/.h is modified.
add_executable(h13_bench tests/bench.c
    src/physics/pmove.c
    src/physics/collision.c
    src/physics/broadphase.c
    src/physics/phys_log.c
    src/map/map_load.c
    src/map/map_zones.c
    src/map/waypoints.c
)

target_include_directories(h13_bench PRIVATE
    csrc
    src
)

target_compile_definitions(h13_bench PRIVATE
    SV_STEPSIZE=${SV_STEPSIZE}
    ASSETS_ROOT="${CMAKE_SOURCE_DIR}/../assets"
)

# A benchmark must run at the optimisation level of the build it represents.
target_compile_options(h13_bench PRIVATE -Wall -Wextra -O2)

if(WIN32)
    target_link_libraries(h13_bench m)
else()
    target_link_libraries(h13_bench m)
endif()
