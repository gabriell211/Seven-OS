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
    property size normalGeometry: Qt.size(0, 0)
    property real normalWidth: Math.min(1060, parent.width - (parent.width > 960 ? 94 : 24))
    property real normalHeight: Math.min(706, parent.height - (parent.height > 680 ? 48 : 16))
    property real posX: Math.round((parent.width - width) / 2) + index % 4 * 22
    property real posY: Math.round((parent.height - height) / 2) + index % 4 * 18
    readonly property bool expanded: maximized || fullscreen
    readonly property bool current: host.activeFrame === frame
    readonly property var toplevel: client ? client.toplevel : null
    readonly property string identity: toplevel && typeof SevenIcons !== "undefined"
                                       ? SevenIcons.windowProduct(toplevel, toplevel.appId) : ""
    readonly property string product: identity.startsWith("xwayland:") ? identity.slice(9) : identity
    readonly property string appId: toplevel ? toplevel.appId.toLowerCase() : ""
    readonly property bool xDisplay: identity === "xwayland" || identity.startsWith("xwayland:") || appId === "xwayland"
    readonly property string clientIcon: {
        if (product && product !== "xwayland") return "qrc:/seven/store-icons/" + product + ".svg"
        if (toplevel && typeof SevenIcons !== "undefined") {
            const supplied = SevenIcons.iconFor(toplevel, SevenIcons.revision)
            if (supplied) return supplied
            if (!appKey && !xDisplay) {
                const themed = SevenIcons.applicationIcon(toplevel.appId)
                if (themed) return themed
            }
        }
        if (appId === "seven-text") return "qrc:/seven/icons/file.svg"
        return appKey ? host.icon(appKey) : host.glyph(xDisplay ? "windows" : "apps")
    }
    // Without a decoration negotiation, xdg-shell puts the client in charge.
    // Seven's bare main windows and rootful Xwayland need compositor controls.
    // An override only lasts for this toplevel and never changes other clients.
    property int frameOverride: -1
    readonly property bool bareWindow: xDisplay || (!!toplevel && !toplevel.parentToplevel && appId !== "seven-mail" &&
        (appId === "seven-text" || appId === "seven-setup" || appId.startsWith("os.seven.")
         || Object.keys(host.catalog).includes(appId)))
    readonly property bool clientFrame: frameOverride >= 0 ? frameOverride === 0
        : !!toplevel && !bareWindow && (product === "seven-desk"
                                       || toplevel.decorationMode !== XdgToplevel.ServerSideDecoration)
    // Toolkits create invisible helper surfaces for clipboard and tray events.
    // A minimized window still has a buffer and must keep its task button.
    readonly property bool taskVisible: !!view.surface && view.surface.hasContent
                                        && view.width > 2 && view.height > 2
    readonly property bool nativeSize: clientFrame && !expanded && view.width > 0 && view.height > 0
    readonly property string caption: product === "anydesk" ? "AnyDesk"
                                      : product === "teamviewer" ? "TeamViewer"
                                      : product === "seven-desk" ? "Seven Desk"
                                      : toplevel ? (toplevel.title || toplevel.appId || "Aplicativo") : ""
    readonly property string appKey: {
        const key = appId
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
    function bindPosition() {
        x = Qt.binding(() => expanded ? 0 : Math.max(0, Math.min(posX, parent.width - width)))
        y = Qt.binding(() => expanded ? 0 : Math.max(0, Math.min(posY, parent.height - height)))
    }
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
        else if (clientFrame && normalGeometry.width > 0 && normalGeometry.height > 0) {
            toplevel.sendUnmaximized(normalGeometry)
            normalGeometry = Qt.size(0, 0)
        } else if (clientFrame && view.width <= parent.width && view.height <= parent.height)
            toplevel.sendUnmaximized()
        else toplevel.sendUnmaximized(size)
    }
    // A persistent X11 helper may receive a larger buffer while its viewport
    // still targets 1x1. Ask only on a size change that crosses the dock limit.
    Connections {
        target: view.surface
        function onBufferSizeChanged() {
            if (frame.product === "seven-desk") helperResize.restart()
        }
    }
    Timer {
        id: helperResize
        interval: 45
        onTriggered: {
            const surface = view.surface
            if (!surface || !surface.hasContent || !frame.toplevel || frame.expanded) return
            const scale = Math.max(1, surface.bufferScale)
            const w = Math.round(surface.bufferSize.width / scale)
            const h = Math.round(surface.bufferSize.height / scale)
            if (w < 1 || h < 1 || (w <= 2 || h <= 2) === (view.width <= 2 || view.height <= 2)) return
            frame.toplevel.sendUnmaximized(Qt.size(w, h))
        }
    }
    onWidthChanged: configureLater.restart()
    onHeightChanged: configureLater.restart()
    onClientFrameChanged: configureLater.restart()
    onExpandedChanged: configureLater.restart()
    onFullscreenChanged: {
        // A compositor shortcut bypasses Qt's handler for client requests.
        // Save the logical size without the client-side shadow margins.
        if (fullscreen && !maximized && clientFrame && client) {
            const geometry = client.windowGeometry
            normalGeometry = Qt.size(geometry.width, geometry.height)
        }
        configureLater.restart()
    }
    Component.onCompleted: { bindPosition(); configure() }
    Timer { id: configureLater; interval: 24; onTriggered: frame.configure() }
    Connections {
        target: frame.toplevel
        function onSetMinimized() { frame.host.minimize(frame) }
        function onSetMaximized() { frame.maximized = true }
        function onUnsetMaximized() { frame.maximized = false }
        function onSetFullscreen() { frame.fullscreen = true }
        function onUnsetFullscreen() { frame.fullscreen = false }
        function onFullscreenChanged() {
            // Qt moves the item on acknowledgement, after the compositor
            // has already restored the Seven frame. Reapply its saved position.
            if (!frame.toplevel.fullscreen && !frame.clientFrame)
                Qt.callLater(frame.bindPosition)
        }
    }
    TapHandler {
        acceptedButtons: Qt.AllButtons
        onPressedChanged: if (pressed && !frame.current) frame.host.activate(frame)
    }
    Repeater {
        model: frame.expanded || frame.clientFrame ? 0 : 4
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
        visible: !frame.clientFrame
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
