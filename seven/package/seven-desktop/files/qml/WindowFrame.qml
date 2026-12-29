import QtQuick
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell

Item {
    id: frame
    required property var host
    required property var client
    required property int index
    property bool wasVisible: false
    property bool minimized: false
    property bool maximized: false
    property bool fullscreen: false
    property real normalWidth: Math.min(1060, parent.width - (parent.width > 960 ? 94 : 24))
    property real normalHeight: Math.min(706, parent.height - (parent.height > 680 ? 48 : 16))
    property real posX: Math.round((parent.width - width) / 2) + index % 4 * 22
    property real posY: Math.round((parent.height - height) / 2) + index % 4 * 18
    readonly property bool expanded: maximized || fullscreen
    readonly property bool current: host.activeFrame === frame
    readonly property var toplevel: client ? client.toplevel : null
    readonly property string clientIcon: toplevel && typeof SevenIcons !== "undefined"
                                         ? SevenIcons.iconFor(toplevel, SevenIcons.revision) : ""
    // The GTK windows of Mail and the system keyring prompt include
    // their own title bar and transparent shadow in the committed surface.
    readonly property bool gtkFrame: !!toplevel && toplevel.decorationMode !== XdgToplevel.ServerSideDecoration
                                     && (toplevel.appId === "seven-mail" || toplevel.appId === "gcr-prompter")
    // Wine and Waydroid also provide their own caption and controls.
    readonly property bool clientFrame: gtkFrame || (!!toplevel && toplevel.decorationMode !== XdgToplevel.ServerSideDecoration
                                                    && (/\.exe$/i.test(toplevel.appId)
                                                        || /^waydroid\..+/i.test(toplevel.appId)))
    readonly property bool nativeSize: clientFrame && !expanded && view.width > 0 && view.height > 0
    readonly property string caption: toplevel ? (toplevel.title || toplevel.appId || "Aplicativo") : ""
    readonly property string appKey: {
        const key = toplevel ? toplevel.appId.toLowerCase() : ""
        if (key.startsWith("waydroid.")) {
            // Keep the package ID's original case and only offer shortcuts for exported apps.
            const app = "android:" + toplevel.appId.slice(9)
            return SevenSystem.androidApps()[app] ? app : ""
        }
        if (key === "foot") return "seven-terminal"
        if (key === "os.seven.browser") return "seven-browser"
        if (key === "os.seven.setup") return "seven-setup"
        return Object.keys(host.catalog).includes(key) ? key : ""
    }
    signal destroyedByClient()
    x: expanded ? 0 : Math.max(0, Math.min(posX, parent.width - width))
    y: expanded ? 0 : Math.max(0, Math.min(posY, parent.height - height))
    width: expanded ? parent.width : Math.min(parent.width, nativeSize ? view.width : normalWidth)
    height: fullscreen ? host.height : maximized ? parent.height : Math.min(parent.height, nativeSize ? view.height : normalHeight)
    visible: !minimized

    function closeWindow() { if (toplevel) toplevel.sendClose() }
    function focusClient() { if (client && view.surface) view.takeFocus() }
    function configure() {
        if (!toplevel) return
        const size = Qt.size(Math.max(1, width), Math.max(1, height - titleBar.height))
        if (fullscreen) toplevel.sendFullscreen(size)
        else if (maximized) toplevel.sendMaximized(size)
        else if (clientFrame) toplevel.sendUnmaximized()
        else toplevel.sendUnmaximized(size)
    }
    onWidthChanged: configureLater.restart()
    onHeightChanged: configureLater.restart()
    onClientFrameChanged: configureLater.restart()
    onExpandedChanged: configureLater.restart()
    onFullscreenChanged: configureLater.restart()
    Component.onCompleted: configure()
    Timer { id: configureLater; interval: 24; onTriggered: frame.configure() }
    Connections {
        target: frame.toplevel
        function onSetMinimized() { frame.host.minimize(frame) }
        function onSetMaximized() { frame.maximized = true }
        function onUnsetMaximized() { frame.maximized = false }
        function onSetFullscreen() { frame.fullscreen = true }
        function onUnsetFullscreen() { frame.fullscreen = false }
    }
    TapHandler {
        acceptedButtons: Qt.AllButtons
        onPressedChanged: if (pressed && !frame.current) frame.host.activate(frame)
    }
    Repeater {
        model: frame.expanded || frame.gtkFrame ? 0 : 4
        delegate: Rectangle {
            required property int index
            x: -1 - index * 3
            y: index === 0 ? -1 : index
            width: frame.width - 2 * x
            height: frame.height - 2 * x
            radius: 15 - x
            color: frame.current ? "#1e020713" : "#0e050818"
            border.color: index === 0 ? frame.host.edge : "transparent"
        }
    }
    Rectangle {
        id: titleBar
        width: parent.width
        height: visible ? (frame.host.compact ? 36 : 41) : 0
        visible: !frame.fullscreen && !frame.clientFrame
        radius: frame.maximized ? 0 : 15
        color: frame.host.light ? "#f4f7fc" : "#111c2d"
        Rectangle {
            width: parent.width
            height: parent.radius
            anchors.bottom: parent.bottom
            color: parent.color
        }
        Image {
            x: 14
            anchors.verticalCenter: parent.verticalCenter
            width: 22; height: width
            source: frame.clientIcon || frame.host.icon(frame.appKey)
            sourceSize: Qt.size(48,48)
        }
        Text {
            x: 45; width: parent.width - 186
            anchors.verticalCenter: parent.verticalCenter
            color: frame.current ? frame.host.ink : frame.host.muted
            text: frame.caption
            textFormat: Text.PlainText
            font.pixelSize: 14
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }
        MouseArea {
            width: parent.width - buttons.width - 8
            height: parent.height
            property point origin
            onPressed: mouse => {
                frame.host.activate(frame)
                origin = Qt.point(mouse.x, mouse.y)
            }
            onPositionChanged: mouse => {
                if (frame.expanded || !pressed) return
                frame.posX = frame.x + mouse.x - origin.x
                frame.posY = frame.y + mouse.y - origin.y
            }
            onDoubleClicked: frame.maximized = !frame.maximized
        }
        Row {
            id: buttons
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            SidebarButton { width: 37; height: 30; glyph: "minus"; hint: "Minimizar"; onClicked: frame.host.minimize(frame) }
            SidebarButton {
                width: 37; height: 30
                glyph: frame.maximized ? "restore" : "maximize"
                hint: frame.maximized ? "Restaurar" : "Maximizar"
                onClicked: frame.maximized = !frame.maximized
            }
            SidebarButton { width: 37; height: 30; glyph: "close"; hint: "Fechar"; danger: true; onClicked: frame.closeWindow() }
        }
    }
    Rectangle {
        y: titleBar.height
        height: parent.height - y; width: parent.width
        visible: !frame.gtkFrame
        color: frame.host.light ? "#edf2fa" : "#101827"
    }
    ShellSurfaceItem {
        id: view
        anchors.left: parent.left
        anchors.top: titleBar.bottom
        shellSurface: frame.client
        autoCreatePopupItems: true
        focusOnClick: true
        moveItem: frame
        onSurfaceDestroyed: frame.destroyedByClient()
    }
    MouseArea {
        visible: !frame.expanded && !frame.clientFrame
        width: 14; height: 14
        anchors.right: parent.right; anchors.bottom: parent.bottom
        cursorShape: Qt.SizeFDiagCursor
        property point origin
        onPressed: mouse => origin = Qt.point(mouse.x, mouse.y)
        onPositionChanged: mouse => {
            if (!pressed) return
            frame.posX = frame.x
            frame.posY = frame.y
            frame.normalWidth = Math.min(frame.parent.width - frame.x, Math.max(590, frame.width + mouse.x - origin.x))
            frame.normalHeight = Math.min(frame.parent.height - frame.y, Math.max(425, frame.height + mouse.y - origin.y))
        }
    }
}
