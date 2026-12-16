# cy745/fpcalc's own CMakeLists, with its folder passed in (FPCALC_DIR) instead of found next to it: Chromaprint
# with KissFFT, FFmpeg's libavutil and libswresample (prebuilt static, LGPL 2.1) for resampling, MediaCodec (NDK) for
# decoding.
cmake_minimum_required(VERSION 3.22.1)
cmake_policy(SET CMP0077 NEW)
set(CMAKE_POLICY_DEFAULT_CMP0077 NEW)
set(CMAKE_CXX_STANDARD 14)
set(CMAKE_BUILD_TYPE "RELEASE")
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE NEVER)
project("fpcalc")

set(SRC ${FPCALC_DIR}/src/main/cpp)
set(BUILD_TESTS OFF)
set(BUILD_TOOLS OFF)
set(FFT_LIB "kissfft")
set(AUDIO_PROCESSOR_LIB "swresample")
set(EXTERNAL_LIBRARY_DIR ${FPCALC_DIR}/libs/${ANDROID_ABI})
set(FFMPEG_LIBS ${EXTERNAL_LIBRARY_DIR}/lib)
set(FFMPEG_INCLUDE ${EXTERNAL_LIBRARY_DIR}/include)
set(ENV{FFMPEG_DIR} ${EXTERNAL_LIBRARY_DIR})
set(ENV{KISSFFT_ROOT} ${SRC}/chromaprint/src/3rdparty/kissfft)

add_library(lib_swresample STATIC IMPORTED)
set_target_properties(lib_swresample PROPERTIES IMPORTED_LOCATION ${FFMPEG_LIBS}/libswresample.a)
add_library(lib_avutil STATIC IMPORTED)
set_target_properties(lib_avutil PROPERTIES IMPORTED_LOCATION ${FFMPEG_LIBS}/libavutil.a)

add_subdirectory(${SRC}/chromaprint chromaprint)
add_library(fpcalc SHARED ${SRC}/fpcalc.cpp ${SRC}/fpcalc_jni.cpp ${SRC}/fpcalc_reader.cpp)
target_include_directories(fpcalc PRIVATE ${FFMPEG_INCLUDE} ${SRC} ${SRC}/chromaprint/src)
target_link_libraries(fpcalc android mediandk log chromaprint lib_avutil lib_swresample)
