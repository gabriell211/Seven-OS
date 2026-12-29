# SPDX-License-Identifier: MIT
cmake_minimum_required(VERSION 3.21)
project(GuardAppsTests LANGUAGES CXX)

set(CMAKE_AUTOMOC ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core DBus Gui Network Test)
find_package(LibArchive REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(GIO REQUIRED IMPORTED_TARGET gio-2.0)
set(android "${CMAKE_CURRENT_SOURCE_DIR}/../../package/seven-android/files/src")
set(browser "${CMAKE_CURRENT_SOURCE_DIR}/../../package/seven-browser/files/src")
# run.py stages copies with the absolute path of the test double.
add_executable(check-apps check.cpp "${STAGE}/Phone.cpp" "${STAGE}/download.cpp"
    "${android}/Phone.hpp" "${android}/Device.cpp" "${android}/ApkInfo.cpp")
target_include_directories(check-apps PRIVATE "${android}" "${browser}")
target_compile_features(check-apps PRIVATE cxx_std_20)
target_link_libraries(check-apps PRIVATE Qt6::Core Qt6::DBus Qt6::Gui Qt6::Network Qt6::Test
    LibArchive::LibArchive PkgConfig::GIO)
