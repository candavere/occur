# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# A CMake consumer of an installed Occur C ABI (scripts/c_smoke.sh builds it
# against a staged scripts/c_install.sh prefix): the C quickstart linked
# against the shared and the static library.
cmake_minimum_required(VERSION 3.16)
project(occur_cmake_consumer C)
find_package(Occur 0.2 CONFIG REQUIRED)
add_executable(consumer_shared ${CMAKE_CURRENT_SOURCE_DIR}/../c/smoke.c)
target_link_libraries(consumer_shared PRIVATE Occur::occur)
add_executable(consumer_static ${CMAKE_CURRENT_SOURCE_DIR}/../c/smoke.c)
target_link_libraries(consumer_static PRIVATE Occur::occur_static)
