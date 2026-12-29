cmake_minimum_required(VERSION 3.21)
project(SevenAndroid VERSION 0.2.0 LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core DBus)
find_package(LibArchive REQUIRED)
add_executable(seven-android
    src/main.cpp src/Phone.cpp src/Phone.hpp
    src/ApkInfo.cpp src/ApkInfo.hpp
    src/Device.cpp src/Device.hpp)
target_link_libraries(seven-android PRIVATE Qt6::Core Qt6::DBus LibArchive::LibArchive)
install(TARGETS seven-android RUNTIME DESTINATION bin)
install(PROGRAMS runtime/seven-android-prepare DESTINATION libexec)
