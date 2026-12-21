cmake_minimum_required(VERSION 3.4.1)

project(canvasrapier2dnativev8)

set(CMAKE_CXX_STANDARD 20)

if ("${ANDROID_ABI}" MATCHES "armeabi-v7a$")
  set(RUST_BUILD_TARGET "armv7-linux-androideabi")
elseif ("${ANDROID_ABI}" MATCHES "arm64-v8a$")
  set(RUST_BUILD_TARGET "aarch64-linux-android")
elseif ("${ANDROID_ABI}" MATCHES "x86_64$")
  set(RUST_BUILD_TARGET "x86_64-linux-android")
elseif ("${ANDROID_ABI}" MATCHES "x86$")
  set(RUST_BUILD_TARGET "i686-linux-android")
endif ()

get_filename_component(PROJECT_ROOT_DIR ${PROJECT_SOURCE_DIR} DIRECTORY)
get_filename_component(PROJECT_NATIVE_ROOT_DIR "${PROJECT_ROOT_DIR}/../../../.." ABSOLUTE)

set(RAPIER_LIB ${PROJECT_NATIVE_ROOT_DIR}/target/${RUST_BUILD_TARGET}/release-physics/libcanvasrapier2d.a)
if (NOT EXISTS ${RAPIER_LIB})
  message(FATAL_ERROR "${RAPIER_LIB} is missing: run tools/scripts/build-physics-android.sh canvas-rapier2d-c ${RUST_BUILD_TARGET}")
endif ()

set(COMMON_FLAGS "-std=c++20 -fvisibility=hidden -fvisibility-inlines-hidden -pthread -Werror -Wno-unused-result -mstackrealign -fexceptions -DV8_31BIT_SMIS_ON_64BIT_ARCH -Wno-vla-extension -Wno-deprecated -O3")
if ("${ANDROID_ABI}" MATCHES "arm64-v8a$" OR "${ANDROID_ABI}" MATCHES "x86_64$")
  set(COMMON_FLAGS "${COMMON_FLAGS} -DV8_COMPRESS_POINTERS")
endif ()
set(CMAKE_CXX_FLAGS ${COMMON_FLAGS})

set(CPP_DIR ${PROJECT_NATIVE_ROOT_DIR}/packages/canvas-rapier2d/platforms/ios/src/cpp)

# canvas's vendored V8 headers and libNativeScript.so (build-time only, not a package dependency).
set(CANVAS_ANDROID_MODULE_DIR ${PROJECT_NATIVE_ROOT_DIR}/packages/canvas/src-native/canvas-android/canvas)

add_library(canvasrapier2dnativev8 SHARED
        ${CPP_DIR}/Rapier2DModule.cpp
        ${CPP_DIR}/Rapier2DGenerated.cpp
)

target_include_directories(canvasrapier2dnativev8 PRIVATE
        ${CANVAS_ANDROID_MODULE_DIR}/src/main/cpp
        ${CANVAS_ANDROID_MODULE_DIR}/src/main/cpp/include
        ${CPP_DIR}
)

set_target_properties(canvasrapier2dnativev8 PROPERTIES
        CXX_STANDARD 20
        CXX_EXTENSIONS OFF
        POSITION_INDEPENDENT_CODE ON
)

find_library(system-log log)

target_link_libraries(canvasrapier2dnativev8
        ${system-log}
        ${CANVAS_ANDROID_MODULE_DIR}/src/main/jniLibs/${ANDROID_ABI}/libNativeScript.so
        ${RAPIER_LIB}
)

# Only NSMain leaves the library; the engine's symbols stay inside it.
target_link_options(canvasrapier2dnativev8 PRIVATE "-Wl,-z,max-page-size=16384" "-Wl,--exclude-libs,ALL" "-Wl,--gc-sections")

add_custom_command(TARGET canvasrapier2dnativev8 POST_BUILD COMMAND ${CMAKE_STRIP} --strip-unneeded $<TARGET_FILE:canvasrapier2dnativev8>)
