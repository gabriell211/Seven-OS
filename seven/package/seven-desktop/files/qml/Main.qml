import QtQuick
import QtQuick.Window
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell

WaylandCompositor {
    socketName: "wayland-0"

    TextInputManagerV3 {}
    XdgShell {
        onToplevelCreated: (toplevel, xdgSurface) => workspace.addWindow(xdgSurface)
    }
    XdgDecorationManagerV1 { preferredMode: XdgToplevel.ServerSideDecoration }

    WaylandOutput {
        sizeFollowsWindow: true
        window: Window {
            objectName: "sevenCompositorWindow"
            width: Screen.width
            height: Screen.height
            visible: true
            visibility: Window.FullScreen
            color: "#0a1321"
            title: "Seven OS"

            function toggleStart() { workspace.toggle("start") }

            Desktop {
                id: workspace
                anchors.fill: parent
            }
        }
    }
}
