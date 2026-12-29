cmake_minimum_required(VERSION 3.21)

project(SevenDesktop VERSION 0.1.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS
    Core
    DBus
    Gui
    Qml
    Quick
    WaylandCompositor
    WaylandCompositorXdgShell
)

qt_standard_project_setup(REQUIRES 6.5)
find_package(PkgConfig REQUIRED)
pkg_check_modules(WaylandServer REQUIRED IMPORTED_TARGET wayland-server>=1.14)
find_program(WAYLAND_SCANNER wayland-scanner REQUIRED)

qt_add_executable(seven-desktop
    src/main.cpp
    src/SevenIconBridge.cpp
    src/SevenIconBridge.hpp
    src/SevenPointer.cpp
    src/SevenPointer.hpp
    src/SystemBridge.cpp
    src/SystemBridge.hpp
)

function(seven_server_protocol name xml)
    set(input "${CMAKE_CURRENT_SOURCE_DIR}/${xml}")
    set(header "${CMAKE_CURRENT_BINARY_DIR}/${name}-server-protocol.h")
    set(code "${CMAKE_CURRENT_BINARY_DIR}/${name}-protocol.c")
    add_custom_command(OUTPUT "${header}" "${code}"
        COMMAND "${WAYLAND_SCANNER}" server-header "${input}" "${header}"
        COMMAND "${WAYLAND_SCANNER}" private-code "${input}" "${code}"
        DEPENDS "${input}" VERBATIM)
    target_sources(seven-desktop PRIVATE "${header}" "${code}")
endfunction()
target_include_directories(seven-desktop PRIVATE "${CMAKE_CURRENT_BINARY_DIR}")
seven_server_protocol(xdg-shell protocols/xdg-shell.xml)
seven_server_protocol(xdg-toplevel-icon protocols/xdg-toplevel-icon-v1.xml)
seven_server_protocol(relative-pointer protocols/relative-pointer-unstable-v1.xml)
seven_server_protocol(pointer-constraints protocols/pointer-constraints-unstable-v1.xml)

set(shell_components Main Desktop GlassPanel SidebarButton MetricCard
    DesktopIcons DesktopFileMenu DesktopContext DesktopMenu MenuAction
    Taskbar StartMenu ControlCenter CalendarPanel WindowFrame)
foreach(component IN LISTS shell_components)
    list(APPEND shell_files "qml/${component}.qml")
    set_source_files_properties(qml/${component}.qml PROPERTIES QT_RESOURCE_ALIAS "${component}.qml")
endforeach()

qt_add_qml_module(seven-desktop
    URI Seven.Desktop
    VERSION 1.0
    QML_FILES ${shell_files}
)

file(GLOB artwork CONFIGURE_DEPENDS "icons/*.svg" "wallpapers/*")
qt_add_resources(seven-desktop "seven_desktop_icons"
    PREFIX "/seven"
    BASE "${CMAKE_CURRENT_SOURCE_DIR}"
    FILES ${artwork}
)
# Use the same local artwork as Seven Store, including in out-of-tree builds.
set(SEVEN_VENDOR_ICON_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../seven-core-apps/files/store-icons"
    CACHE PATH "Directory of Seven Store application icons")
file(GLOB window_icons CONFIGURE_DEPENDS "${SEVEN_VENDOR_ICON_DIR}/*.svg")
qt_add_resources(seven-desktop "seven_window_icons"
    PREFIX "/seven/store-icons"
    BASE "${SEVEN_VENDOR_ICON_DIR}"
    FILES ${window_icons}
)
install(FILES icons/seven-browser.svg icons/seven-android.svg icons/seven-setup.svg icons/seven-games.svg icons/seven-mail.svg DESTINATION share/icons/hicolor/scalable/apps)

target_link_libraries(seven-desktop PRIVATE
    PkgConfig::WaylandServer
    Qt6::Core
    Qt6::DBus
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::WaylandCompositor
    Qt6::WaylandCompositorXdgShell
)

install(TARGETS seven-desktop
    RUNTIME DESTINATION bin
)
install(FILES 70-seven-tablet.rules DESTINATION lib/udev/rules.d)
