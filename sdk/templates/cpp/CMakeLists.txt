cmake_minimum_required(VERSION 3.22)
project(mymod LANGUAGES CXX)

set(SKYMOD_SDK ${CMAKE_CURRENT_SOURCE_DIR}/../.. CACHE PATH "The folder of the SDK, with include in it")

add_library(mymod SHARED mod.cpp)
target_compile_features(mymod PRIVATE cxx_std_20)
target_compile_options(mymod PRIVATE -Wall -Wextra -fvisibility=hidden)
target_include_directories(mymod PRIVATE ${SKYMOD_SDK}/include)
target_link_options(mymod PRIVATE -s -static-libstdc++ -Wl,--exclude-libs,ALL -Wl,-z,max-page-size=16384)
