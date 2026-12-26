import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell

WaylandCompositor {
    id: compositor
    socketName: "wayland-0"

    property color neonBlue: "#1488ff"
    property color neonPurple: "#923cff"
    property color panelColor: "#d0071022"

    ListModel {
        id: shellSurfaces
    }

    XdgShell {
        onToplevelCreated: (toplevel, xdgSurface) => {
            shellSurfaces.append({ surface: xdgSurface, minimized: false })
        }
    }

    XdgDecorationManagerV1 {
        preferredMode: XdgToplevel.ServerSideDecoration
    }

    WaylandOutput {
        sizeFollowsWindow: true

        window: Window {
            id: rootWindow
            objectName: "sevenCompositorWindow"

            Shortcut {
                sequence: "Ctrl+Alt+B"
                onActivated: SevenSystem.openBrowser("", true)
            }

            function showHome() {
                for (let i = 0; i < shellSurfaces.count; ++i)
                    shellSurfaces.setProperty(i, "minimized", true)
            }

            width: 1536
            height: 864
            visible: true
            visibility: Window.FullScreen
            color: "#020615"
            title: "Seven OS"

            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#03091c" }
                    GradientStop { position: 0.42; color: "#071c55" }
                    GradientStop { position: 0.72; color: "#28185d" }
                    GradientStop { position: 1.0; color: "#020712" }
                }
            }

            Rectangle {
                width: rootWindow.width * 0.62
                height: rootWindow.height * 0.72
                radius: width / 2
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.verticalCenter: parent.verticalCenter
                color: "#1e4cb4"
                opacity: 0.18
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: parent.top
                anchors.topMargin: 65
                text: "7"
                color: "#246cff"
                opacity: 0.20
                font.pixelSize: Math.min(rootWindow.width, rootWindow.height) * 0.45
                font.bold: true
                rotation: -7
            }

            Item {
                id: clientArea
                z: 1
                property int stackingOrder: 0
                anchors.fill: parent
                anchors.leftMargin: 182
                anchors.rightMargin: 12
                anchors.topMargin: 48
                anchors.bottomMargin: 92

                Repeater {
                    model: shellSurfaces

                    delegate: Item {
                        id: windowFrame

                        required property var surface
                        required property bool minimized
                        required property int index

                        property bool maximized: false
                        property real restoreX: Math.min(24 + (index % 5) * 20, clientArea.width - width)
                        property real restoreY: Math.min(20 + (index % 4) * 20, clientArea.height - height)
                        property real restoreWidth: Math.min(820, clientArea.width)
                        property real restoreHeight: Math.min(614, clientArea.height)

                        Component.onCompleted: {
                            z = ++clientArea.stackingOrder
                            surface.toplevel.sendUnmaximized(Qt.size(width - 2, height - titleBar.height - 2))
                        }
                        onMinimizedChanged: {
                            if (!minimized) z = ++clientArea.stackingOrder
                        }
                        TapHandler {
                            onPressedChanged: if (pressed) windowFrame.z = ++clientArea.stackingOrder
                        }
                        visible: !minimized
                        x: restoreX
                        y: restoreY
                        width: restoreWidth
                        height: restoreHeight

                        Rectangle {
                            anchors.fill: parent
                            color: "#e6080e1c"
                            border.width: 1
                            border.color: "#467bd0"
                            radius: 10
                        }

                        Rectangle {
                            id: titleBar
                            height: 34
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            color: "#d20a1427"
                            radius: 10

                            Text {
                                anchors.left: parent.left
                                anchors.leftMargin: 13
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 130
                                text: windowFrame.surface.toplevel.title || windowFrame.surface.toplevel.appId || "Aplicativo"
                                color: "#eef5ff"
                                font.pixelSize: 12
                                font.bold: true
                                elide: Text.ElideRight
                            }

                            Row {
                                anchors.right: parent.right
                                anchors.rightMargin: 6
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 4

                                Button {
                                    width: 28
                                    height: 25
                                    text: "—"
                                    onClicked: shellSurfaces.setProperty(windowFrame.index, "minimized", true)
                                }

                                Button {
                                    width: 28
                                    height: 25
                                    text: windowFrame.maximized ? "❐" : "□"
                                    onClicked: {
                                        if (!windowFrame.maximized) {
                                            windowFrame.restoreX = windowFrame.x
                                            windowFrame.restoreY = windowFrame.y
                                            windowFrame.restoreWidth = windowFrame.width
                                            windowFrame.restoreHeight = windowFrame.height
                                            windowFrame.x = 0
                                            windowFrame.y = 0
                                            windowFrame.width = clientArea.width
                                            windowFrame.height = clientArea.height
                                            windowFrame.maximized = true
                                            windowFrame.surface.toplevel.sendMaximized(
                                                Qt.size(clientArea.width, Math.max(1, clientArea.height - titleBar.height))
                                            )
                                        } else {
                                            windowFrame.x = windowFrame.restoreX
                                            windowFrame.y = windowFrame.restoreY
                                            windowFrame.width = windowFrame.restoreWidth
                                            windowFrame.height = windowFrame.restoreHeight
                                            windowFrame.maximized = false
                                            windowFrame.surface.toplevel.sendUnmaximized(
                                                Qt.size(
                                                    Math.max(1, windowFrame.restoreWidth),
                                                    Math.max(1, windowFrame.restoreHeight - titleBar.height)
                                                )
                                            )
                                        }
                                    }
                                }

                                Button {
                                    width: 28
                                    height: 25
                                    text: "×"
                                    onClicked: windowFrame.surface.toplevel.sendClose()
                                }
                            }

                            DragHandler {
                                target: windowFrame
                                enabled: !windowFrame.maximized
                                xAxis.minimum: 0
                                xAxis.maximum: Math.max(0, clientArea.width - windowFrame.width)
                                yAxis.minimum: 0
                                yAxis.maximum: Math.max(0, clientArea.height - windowFrame.height)
                            }
                        }

                        ShellSurfaceItem {
                            id: surfaceItem
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: titleBar.bottom
                            anchors.bottom: parent.bottom
                            anchors.margins: 1
                            shellSurface: windowFrame.surface
                            moveItem: windowFrame

                            onSurfaceDestroyed: {
                                if (windowFrame.index >= 0 && windowFrame.index < shellSurfaces.count) {
                                    shellSurfaces.remove(windowFrame.index)
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: topBar
                height: 48
                anchors.left: sidebar.right
                anchors.right: parent.right
                anchors.top: parent.top
                color: "#b0050b1a"

                TextField {
                    id: webAddress
                    anchors.left: parent.left
                    anchors.leftMargin: 18
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(390, topBar.width - topStatus.width - 54)
                    height: 32
                    visible: width >= 220
                    leftPadding: 36
                    rightPadding: 12
                    color: "#eff8ff"
                    placeholderTextColor: "#adc5e8"
                    placeholderText: "Abrir endereço no Seven Browser"
                    Accessible.name: placeholderText
                    maximumLength: 4096
                    selectByMouse: true
                    onAccepted: {
                        if (SevenSystem.openBrowser(text, false)) {
                            clear()
                            focus = false
                        }
                    }
                    background: Rectangle {
                        radius: 16
                        color: "#122441"
                        border.color: webAddress.activeFocus ? "#42dfde" : "#294b72"
                        Image {
                            anchors.left: parent.left
                            anchors.leftMargin: 9
                            anchors.verticalCenter: parent.verticalCenter
                            source: "qrc:/seven/icons/seven-browser.svg"
                            sourceSize: Qt.size(40, 40)
                            width: 20
                            height: 20
                        }
                    }
                }

                Row {
                    id: topStatus
                    anchors.right: parent.right
                    anchors.rightMargin: 18
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 18

                    Text { text: "⌕"; color: "#d6e4ff"; font.pixelSize: 22 }
                    Rectangle { width: 1; height: 22; color: "#355388" }
                    Text { text: "▣"; color: "#97bdff"; font.pixelSize: 16 }
                    Text { text: "◖"; color: "#d6e4ff"; font.pixelSize: 18 }
                    Text { text: "⌁"; color: "#d6e4ff"; font.pixelSize: 20 }
                    Text { text: "▤"; color: "#d6e4ff"; font.pixelSize: 16 }

                    Text {
                        id: topClock
                        color: "#ffffff"
                        font.pixelSize: 13
                        text: Qt.formatDateTime(new Date(), "ddd, dd MMM  hh:mm")

                        Timer {
                            interval: 1000
                            running: true
                            repeat: true
                            onTriggered: topClock.text = Qt.formatDateTime(new Date(), "ddd, dd MMM  hh:mm")
                        }
                    }
                }
            }

            GlassPanel {
                id: sidebar
                width: 164
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.top: parent.top
                anchors.topMargin: 32
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 32
                radius: 15

                Column {
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 5

                    Item {
                        width: parent.width
                        height: 66

                        Row {
                            anchors.centerIn: parent
                            spacing: 10

                            Text {
                                text: "7"
                                color: "#1488ff"
                                font.pixelSize: 34
                                font.bold: true
                            }

                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                Text {
                                    text: "SEVEN"
                                    color: "#ffffff"
                                    font.pixelSize: 16
                                    font.bold: true
                                }
                                Text {
                                    text: "OS"
                                    color: "#29a1ff"
                                    font.pixelSize: 13
                                    font.bold: true
                                }
                            }
                        }
                    }

                    SidebarButton { text: "Início"; glyph: "⌂"; selected: shellSurfaces.count === 0; onClicked: rootWindow.showHome() }
                    SidebarButton {
                        text: "Seven Browser"
                        imageSource: "qrc:/seven/icons/seven-browser.svg"
                        ToolTip.visible: hovered
                        ToolTip.text: "Nova janela  •  Ctrl+Alt+B"
                        onClicked: SevenSystem.launch("seven-browser")
                    }
                    SidebarButton { text: "Arquivos"; glyph: "▰"; onClicked: SevenSystem.launch("seven-files") }
                    SidebarButton { text: "Configurações"; glyph: "⚙"; onClicked: SevenSystem.launch("seven-settings") }
                    SidebarButton { text: "Loja"; glyph: "▣"; onClicked: SevenSystem.launch("seven-store") }
                    SidebarButton { text: "Terminal"; glyph: "▤"; onClicked: SevenSystem.launch("seven-terminal") }
                    SidebarButton { text: "Monitor"; glyph: "▥"; onClicked: SevenSystem.launch("seven-monitor") }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: "#203154"
                        opacity: 0.8
                    }

                    Item { width: 1; height: Math.max(0, sidebar.height - 536) }

                    Row {
                        width: parent.width
                        height: 42
                        spacing: 8
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 17
                            color: "#3c64dc"
                            Text {
                                anchors.centerIn: parent
                                text: "●"
                                color: "#ffffff"
                            }
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            Text { text: "seven"; color: "#ffffff"; font.pixelSize: 12 }
                            Text { text: "Seven OS"; color: "#8798b8"; font.pixelSize: 10 }
                        }
                    }

                    Button {
                        width: 44
                        height: 44
                        anchors.horizontalCenter: parent.horizontalCenter
                        id: shutdownButton
                        enabled: !SevenSystem.powerPending
                        Accessible.name: "Desligar o computador"
                        onClicked: powerDialog.open()

                        background: Rectangle {
                            radius: 22
                            color: shutdownButton.hovered ? "#26365c" : "#101a32"
                        }

                        contentItem: Text {
                            text: "⏻"
                            color: "#ffffff"
                            font.pixelSize: 20
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }

            Dialog {
                id: powerDialog
                title: "Desligar o computador?"
                modal: true
                anchors.centerIn: parent
                standardButtons: Dialog.Yes | Dialog.Cancel
                onAccepted: SevenSystem.powerOff()
                Label { text: "Salve os arquivos abertos antes de continuar." }
            }

            Column {
                anchors.left: sidebar.right
                anchors.leftMargin: 48
                anchors.top: topBar.bottom
                anchors.topMargin: 54
                spacing: 6

                Text {
                    id: heroClock
                    text: Qt.formatDateTime(new Date(), "hh:mm")
                    color: "#ffffff"
                    font.pixelSize: 78
                    font.weight: Font.Light

                    Timer {
                        interval: 1000
                        running: true
                        repeat: true
                        onTriggered: heroClock.text = Qt.formatDateTime(new Date(), "hh:mm")
                    }
                }

                Text {
                    text: Qt.formatDate(new Date(), "dddd, dd 'de' MMMM yyyy")
                    color: "#d7dcf0"
                    font.pixelSize: 18
                }

                Rectangle {
                    width: 395
                    TapHandler { onTapped: SevenSystem.launch("seven-store") }
                    Shortcut { sequence: "Ctrl+K"; onActivated: SevenSystem.launch("seven-store") }
                    height: 46
                    radius: 23
                    color: "#7a162344"
                    border.width: 1
                    border.color: "#6e73d8"

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 18
                        anchors.rightMargin: 14
                        spacing: 12

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "⌕"
                            color: "#ffffff"
                            font.pixelSize: 23
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Pesquisar aplicativos"
                            color: "#c7bdd8"
                            font.pixelSize: 14
                        }

                        Item { width: 88; height: 1 }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 58
                            height: 27
                            radius: 7
                            color: "#1a2748"
                            border.width: 1
                            border.color: "#536184"

                            Text {
                                anchors.centerIn: parent
                                text: "Ctrl + K"
                                color: "#aebbd4"
                                font.pixelSize: 10
                            }
                        }
                    }
                }
            }

            Column {
                id: rightRail
                width: 248
                visible: rootWindow.width >= 990 && rootWindow.height >= 560
                anchors.right: parent.right
                anchors.rightMargin: 14
                anchors.top: topBar.bottom
                anchors.topMargin: 10
                spacing: 10

                GlassPanel {
                    width: parent.width
                    height: 88

                    Column {
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 8

                        Text {
                            text: SevenSystem.hostname
                            color: "#ffffff"
                            font.pixelSize: 13
                            font.bold: true
                        }

                        Text {
                            text: rootWindow.width + " × " + rootWindow.height + "  •  Wayland"
                            color: "#b2bfd8"
                            font.pixelSize: 12
                        }
                    }
                }

                GlassPanel {
                    width: parent.width
                    height: 128

                    Column {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 9

                        Text {
                            text: "Desempenho do Sistema"
                            color: "#ffffff"
                            font.pixelSize: 12
                            font.bold: true
                        }

                        Row {
                            spacing: 8

                            MetricCard { title: "CPU"; value: SevenSystem.cpuPercent; accent: "#19a7ff" }
                            MetricCard { title: "RAM"; value: SevenSystem.memoryPercent; accent: "#8b5cff" }
                            MetricCard { title: "Disco"; value: SevenSystem.diskPercent; accent: "#34d5ad" }
                        }
                    }
                }

                GlassPanel {
                    width: parent.width
                    height: 176

                    Column {
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 12

                        Text {
                            text: "Sistema"
                            color: "#ffffff"
                            font.pixelSize: 12
                            font.bold: true
                        }

                        Text { text: SevenSystem.osName; color: "#dce6f8"; font.pixelSize: 12 }
                        Text { text: SevenSystem.kernel; color: "#8fa1c2"; font.pixelSize: 10; wrapMode: Text.Wrap }
                        Rectangle { width: parent.width; height: 1; color: "#263856" }
                        Text { text: "Compatibilidade Windows"; color: "#dce6f8"; font.pixelSize: 11 }
                        Text { text: SevenSystem.wineInstalled ? "Wine detectado • Experimental" : "Wine indisponível"; color: SevenSystem.wineInstalled ? "#64b5ff" : "#ff7c87"; font.pixelSize: 10 }
                    }
                }
            }

            GlassPanel {
                id: dock
                height: 66
                width: 590
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 14
                radius: 22

                Row {
                    anchors.centerIn: parent
                    spacing: 12

                    Repeater {
                        model: [
                            { glyph: "7", color: "#147cff", command: "" },
                            { glyph: "", color: "#33dadd", command: "seven-browser" },
                            { glyph: "▰", color: "#f5b536", command: "seven-files" },
                            { glyph: "▤", color: "#1ebcff", command: "seven-terminal" },
                            { glyph: "▣", color: "#5796ff", command: "seven-store" },
                            { glyph: "⚙", color: "#cad7ec", command: "seven-settings" },
                            { glyph: "▥", color: "#4aa7ff", command: "seven-monitor" }
                        ]

                        Button {
                            id: launcher
                            required property var modelData
                            readonly property bool browser: modelData.command === "seven-browser"
                            width: 42
                            height: 42
                            padding: 0
                            Accessible.name: browser ? "Seven Browser" : (modelData.command || "Início")
                            ToolTip.visible: browser && hovered
                            ToolTip.text: "Seven Browser"
                            background: Rectangle {
                                color: launcher.hovered || launcher.visualFocus ? "#274678" : "transparent"
                                radius: 10
                            }
                            contentItem: Item {
                                Image {
                                    visible: launcher.browser
                                    source: launcher.browser ? "qrc:/seven/icons/seven-browser.svg" : ""
                                    sourceSize: Qt.size(64, 64)
                                    anchors.centerIn: parent
                                    width: 32
                                    height: 32
                                }
                                Text {
                                    visible: !launcher.browser
                                    anchors.centerIn: parent
                                    text: launcher.modelData.glyph
                                    color: launcher.modelData.color
                                    font.pixelSize: 22
                                    font.bold: true
                                }
                            }
                            onClicked: {
                                if (modelData.command !== "") {
                                    SevenSystem.launch(modelData.command)
                                } else {
                                    rootWindow.showHome()
                                }
                            }
                        }
                    }

                    Repeater {
                        model: shellSurfaces

                        delegate: Rectangle {
                            required property var surface
                            required property bool minimized
                            required property int index

                            visible: minimized
                            width: visible ? 34 : 0
                            height: 34
                            radius: 9
                            color: runningMouse.containsMouse ? "#31578e" : "#182b4d"

                            Text {
                                anchors.centerIn: parent
                                text: surface.toplevel.title && surface.toplevel.title.length > 0
                                    ? surface.toplevel.title.substring(0, 1).toUpperCase()
                                    : "▣"
                                color: "#ddecff"
                                font.pixelSize: 14
                                font.bold: true
                            }

                            MouseArea {
                                id: runningMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                Accessible.name: "Restaurar janela"
                                onClicked: shellSurfaces.setProperty(index, "minimized", false)
                            }
                        }
                    }

                    Rectangle {
                        width: 1
                        height: 34
                        color: "#34456b"
                    }

                    Text {
                        text: "▱"
                        color: "#7684a0"
                        font.pixelSize: 25
                    }
                }
            }

            Timer {
                interval: 5000
                running: true
                repeat: true
                onTriggered: SevenSystem.refreshMetrics()
            }

            Connections {
                target: SevenSystem

                function onOperationFailed(message) {
                    launchToast.text = message
                    launchToast.visible = true
                    toastTimer.restart()
                }
            }

            Rectangle {
                id: launchToast
                z: 3
                property alias text: toastText.text

                visible: false
                width: 350
                height: Math.max(50, toastText.implicitHeight + 18)
                radius: 12
                color: "#ed101a31"
                border.width: 1
                border.color: "#3d78d5"
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: dock.top
                anchors.bottomMargin: 12

                Text {
                    id: toastText
                    width: parent.width - 18
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    anchors.centerIn: parent
                    color: "#dbe8ff"
                    font.pixelSize: 12
                }

                Timer {
                    id: toastTimer
                    interval: 5000
                    onTriggered: launchToast.visible = false
                }
            }
        }
    }
}
