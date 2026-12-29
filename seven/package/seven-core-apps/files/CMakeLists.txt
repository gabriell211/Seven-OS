cmake_minimum_required(VERSION 3.21)

project(SevenCoreApps VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core DBus Gui Network Qml Quick)

qt_standard_project_setup(REQUIRES 6.5)

set(SEVEN_DESKTOP_SRC "${CMAKE_CURRENT_SOURCE_DIR}/../../seven-desktop/files/src" CACHE PATH
    "Seven desktop session and system APIs")

add_library(seven-app-common STATIC
    ${SEVEN_DESKTOP_SRC}/SystemBridge.cpp
    ${SEVEN_DESKTOP_SRC}/SystemBridge.hpp
    src/SystemInfo.cpp
    src/SystemInfo.hpp
    src/FileModel.cpp
    src/FileModel.hpp
)

target_include_directories(seven-app-common PUBLIC "${SEVEN_DESKTOP_SRC}")
target_link_libraries(seven-app-common PUBLIC Qt6::Core Qt6::DBus Qt6::Gui Qt6::Network)

get_filename_component(seven_shared "${SEVEN_DESKTOP_SRC}/.." ABSOLUTE)
file(GLOB seven_icons CONFIGURE_DEPENDS "${seven_shared}/icons/*.svg")
file(GLOB seven_wallpapers CONFIGURE_DEPENDS "${seven_shared}/wallpapers/*")

function(add_seven_app target qml_file)
    qt_add_executable(${target} src/main.cpp)
    set(qml_resources "qml/${qml_file}")
    if(target STREQUAL "seven-games" OR target STREQUAL "seven-store")
        target_sources(${target} PRIVATE src/Steam.cpp src/Steam.hpp)
        target_compile_definitions(${target} PRIVATE SEVEN_STEAM)
    endif()
    if(target STREQUAL "seven-store")
        target_sources(${target} PRIVATE src/Catalog.cpp src/Catalog.hpp src/Transfer.cpp src/Transfer.hpp)
        target_compile_definitions(${target} PRIVATE SEVEN_STORE)
        list(APPEND qml_resources "qml/Development.js")
        list(FILTER seven_icons EXCLUDE REGEX "/windows(-dark)?[.]svg$")
        file(GLOB store_icons CONFIGURE_DEPENDS "store-icons/*.svg")
        qt_add_resources(${target} "seven_store_art"
            PREFIX "/seven/store"
            BASE "store-icons"
            FILES ${store_icons}
        )
    endif()

    target_compile_definitions(${target} PRIVATE
        SEVEN_APP_NAME="${target}"
        SEVEN_QML_URL="qrc:/seven/${qml_file}"
    )

    qt_add_resources(${target} "${target}_qml"
        PREFIX "/seven"
        BASE "qml"
        FILES ${qml_resources}
    )

    qt_add_resources(${target} "${target}_icons"
        PREFIX "/seven/icons"
        BASE "${seven_shared}/icons"
        FILES ${seven_icons}
    )
    if(target STREQUAL "seven-settings" OR target STREQUAL "seven-games")
        qt_add_resources(${target} "${target}_wallpapers"
            PREFIX "/seven/wallpapers"
            BASE "${seven_shared}/wallpapers"
            FILES ${seven_wallpapers}
        )
    endif()

    target_link_libraries(${target} PRIVATE
        seven-app-common
        Qt6::Qml
        Qt6::Quick
    )

    install(TARGETS ${target} RUNTIME DESTINATION bin)
endfunction()

add_seven_app(seven-files Files.qml)
add_seven_app(seven-settings Settings.qml)
add_seven_app(seven-store Store.qml)
add_seven_app(seven-games Games.qml)
add_seven_app(seven-monitor Monitor.qml)
