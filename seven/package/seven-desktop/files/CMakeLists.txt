cmake_minimum_required(VERSION 3.21)

project(SevenDesktop VERSION 0.1.0 LANGUAGES CXX)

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

qt_add_executable(seven-desktop
    src/main.cpp
    src/SystemBridge.cpp
    src/SystemBridge.hpp
)

foreach(component Main GlassPanel SidebarButton MetricCard)
    set_source_files_properties(qml/${component}.qml PROPERTIES QT_RESOURCE_ALIAS "${component}.qml")
endforeach()

qt_add_qml_module(seven-desktop
    URI Seven.Desktop
    VERSION 1.0
    QML_FILES
        qml/Main.qml
        qml/GlassPanel.qml
        qml/SidebarButton.qml
        qml/MetricCard.qml
)

qt_add_resources(seven-desktop "seven_desktop_icons"
    PREFIX "/seven"
    FILES icons/seven-browser.svg
)
install(FILES icons/seven-browser.svg DESTINATION share/icons/hicolor/scalable/apps)

target_link_libraries(seven-desktop PRIVATE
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
