cmake_minimum_required(VERSION 3.22)
project(seashell LANGUAGES CXX)

set(SKYMOD_SDK ${CMAKE_CURRENT_SOURCE_DIR}/sdk CACHE PATH "The folder of the SDK, with include in it")

if(ANDROID)
  add_library(seashell SHARED src/mod.cpp)
  target_link_options(seashell PRIVATE -s -static-libstdc++ -Wl,--exclude-libs,ALL -Wl,-z,max-page-size=16384)
  set(target seashell)
else()
  # The tests, on the computer that builds it.
  enable_testing()
  add_executable(seashell_tests tests/tests.cpp)
  add_test(NAME seashell COMMAND seashell_tests)
  set(target seashell_tests)
  # The mod itself is only compiled here, with the same warnings, so that it is checked without the NDK.
  add_library(seashell_check OBJECT src/mod.cpp)
  target_compile_features(seashell_check PRIVATE cxx_std_23)
  target_compile_options(seashell_check PRIVATE -Wall -Wextra -Wpedantic -Wconversion -Werror -fvisibility=hidden)
  target_include_directories(seashell_check PRIVATE src ${SKYMOD_SDK}/include)
endif()
target_compile_features(${target} PRIVATE cxx_std_23)
target_compile_options(${target} PRIVATE -Wall -Wextra -Wpedantic -Wconversion -Werror -fvisibility=hidden)
target_include_directories(${target} PRIVATE src ${SKYMOD_SDK}/include)
