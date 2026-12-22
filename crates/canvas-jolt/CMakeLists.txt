cmake_minimum_required(VERSION 3.20)
project(CanvasJolt LANGUAGES C CXX)

# Jolt (the JoltPhysics submodule) with the options crates/canvas-jolt-c/build.rs passes.
add_subdirectory(JoltPhysics/Build Jolt)
if (MSVC)
    # Jolt's CMake picks /fp:fast for MSVC, which with MSVC 14.52 lets stacked dynamic bodies sink
    # through each other. The clang builds never use fast math either.
    target_compile_options(Jolt PRIVATE /fp:precise)
endif()

# The glue links Jolt PUBLIC so it compiles with Jolt's definitions (object layer size, debug
# renderer, ...), which must match the library's.
add_library(canvasjoltglue STATIC JoltGlue.cpp)
target_include_directories(canvasjoltglue PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(canvasjoltglue PUBLIC Jolt)
target_compile_features(canvasjoltglue PRIVATE cxx_std_17)
if (NOT MSVC)
    # Jolt builds without RTTI, so the glue's subclasses of its types must too.
    target_compile_options(canvasjoltglue PRIVATE -fno-rtti)
endif()

install(TARGETS canvasjoltglue DESTINATION lib)
