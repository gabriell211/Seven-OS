import QtQuick
import QtQuick.Controls

Item {
    id: bar
    required property var host
    readonly property bool narrow: width < 1000
    readonly property bool tiny: width < 780
    readonly property int tile: narrow ? 44 : 58
    height: narrow ? 58 : 76

    // Separate surfaces leave the wallpaper visible between each group.
    component Island: GlassPanel {
        anchors.verticalCenter: parent.verticalCenter
        height: bar.narrow ? 48 : 56
        radius: height / 2
    }
    Island {
        x: finder.x - 6
        width: finder.width + 12
    }
    Island {
        x: dock.x - 9
        width: dock.width + 18
        height: bar.height
        radius: bar.narrow ? 20 : 27
    }
    Island {
        x: tray.x - 7
        width: tray.width + 14
    }
    visible: !host.activeFrame || !host.activeFrame.fullscreen || host.panel !== ""

    AbstractButton {
        id: finder
        x: 13
        anchors.verticalCenter: parent.verticalCenter
        height: bar.narrow ? 36 : 40
        width: bar.tiny ? 36 : bar.narrow ? 126 : 188
        hoverEnabled: true
        Accessible.name: "Pesquisar"
        onClicked: bar.host.toggle("start")
        background: Rectangle {
            color: Qt.alpha(bar.host.ink, finder.hovered ? 0.14 : 0)
            border.color: finder.visualFocus ? bar.host.accent : "transparent"
            radius: height / 2
        }
        contentItem: Item {
            Image {
                x: bar.tiny ? 9 : 13
                anchors.verticalCenter: parent.verticalCenter
                width: 18; height: 18
                sourceSize: Qt.size(40,40)
                source: bar.host.glyph("search")
            }
            Text {
                visible: !bar.tiny
                anchors.verticalCenter: parent.verticalCenter
                x: 41; color: bar.host.muted
                text: "Pesquisar"
                font.pixelSize: 14
            }
            Rectangle {
                visible: !bar.narrow
                anchors.right: parent.right
                anchors.rightMargin: 11
                anchors.verticalCenter: parent.verticalCenter
                width: 45; height: 22; radius: 6
                border.color: Qt.alpha(bar.host.ink, 0.16)
                color: Qt.alpha(bar.host.ink, 0.03)
                Text { anchors.centerIn: parent; text: "Super"; color: bar.host.muted; font.pixelSize: 11 }
            }
        }
    }
    Row {
        id: dock
        readonly property real available: tray.x - finder.x - finder.width - 52
        width: Math.min(available, bar.tile * (bar.host.dockItems.length + 1) + 20)
        x: Math.max(finder.x + finder.width + 26, Math.min((bar.width - width) / 2, tray.x - width - 26))
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6
        AbstractButton {
            id: logo
            width: bar.tile; height: width
            hoverEnabled: true
            Accessible.name: "Iniciar"
            ToolTip.text: "Iniciar"
            ToolTip.visible: hovered
            ToolTip.delay: 550
            onClicked: bar.host.toggle("start")
            background: Rectangle {
                radius: 14
                color: bar.host.panel === "start" ? Qt.alpha(bar.host.accent, 0.18)
                     : logo.hovered || logo.visualFocus ? Qt.alpha(bar.host.ink, 0.11) : "transparent"
            }
            contentItem: Item {
                Image {
                    anchors.centerIn: parent
                    width: bar.tile - 10; height: width
                    source: bar.host.icon("seven")
                    sourceSize: Qt.size(96,96)
                    scale: logo.pressed ? 0.9 : logo.hovered ? 1.1 : 1
                    Behavior on scale { NumberAnimation { duration: 120 } }
                }
            }
        }
        Rectangle { width: 1; height: 28; anchors.verticalCenter: parent.verticalCenter; color: Qt.alpha(bar.host.ink, 0.2) }
        ListView {
            id: tasks
            width: Math.max(0, dock.width - bar.tile - 13)
            height: bar.tile
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            model: bar.host.dockItems
            ScrollBar.horizontal: ScrollBar { height: 5; policy: tasks.contentWidth > tasks.width ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            WheelHandler {
                target: null
                onWheel: event => tasks.contentX = Math.max(0, Math.min(tasks.contentWidth - tasks.width,
                                                            tasks.contentX - Math.sign(event.angleDelta.y) * bar.tile))
            }
            delegate: AbstractButton {
                id: task
                required property var modelData
                objectName: "dock-" + modelData.key
                readonly property var frame: modelData.frame
                readonly property bool current: !!frame && frame === bar.host.activeFrame
                width: Math.max(36, Math.min(bar.tile, tasks.width / tasks.count))
                height: bar.tile
                hoverEnabled: true
                Accessible.name: frame ? frame.caption : bar.host.label(modelData.key)
                ToolTip.text: Accessible.name
                ToolTip.visible: hovered && !pressed && bar.host.panel !== "application"
                ToolTip.delay: 520
                onClicked: {
                    if (!frame) bar.host.launch(modelData.key)
                    else if (current && !bar.host.panel) bar.host.minimize(frame)
                    else bar.host.activate(frame)
                }
                TapHandler {
                    acceptedButtons: Qt.MiddleButton | Qt.RightButton
                    onTapped: (point, button) => {
                        if (button === Qt.RightButton) {
                            const at = task.mapToItem(bar.host, task.width / 2, 0)
                            bar.host.appMenu(task.modelData.key, task.frame, at.x)
                        } else if (task.modelData.key === "seven-browser") SevenSystem.openBrowser("", true)
                        else if (task.modelData.key) bar.host.launch(task.modelData.key)
                    }
                }
                background: Rectangle {
                    anchors.fill: parent
                    anchors.margins: 2
                    radius: 12
                    color: Qt.alpha(bar.host.ink, task.hovered || task.visualFocus ? 0.13 : task.current ? 0.08 : 0)
                }
                contentItem: Item {
                    Image {
                        width: Math.min(task.width - 3, bar.tile - 10)
                        height: width
                        sourceSize: Qt.size(96,96)
                        source: (task.modelData.frame && task.modelData.frame.clientIcon) || bar.host.icon(task.modelData.key)
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: task.hovered ? -4 : -1
                        scale: task.pressed ? 0.9 : task.hovered ? 1.12 : 1
                        Behavior on scale { NumberAnimation { duration: 130 } }
                        Behavior on anchors.verticalCenterOffset { NumberAnimation { duration: 100 } }
                    }
                    Rectangle {
                        visible: !!task.frame
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: parent.height - 4
                        width: task.current ? 17 : 6; height: 3; radius: 2
                        color: task.current ? bar.host.accent : bar.host.muted
                    }
                }
            }
        }
    }
    Row {
        id: tray
        anchors.right: parent.right
        anchors.rightMargin: 9
        anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        AbstractButton {
            id: devices
            width: bar.tiny ? 56 : 79; height: bar.tile - 8
            hoverEnabled: true
            Accessible.name: "Controles rápidos"
            onClicked: bar.host.toggle("controls")
            background: Rectangle {
                radius: 11
                color: devices.hovered || devices.visualFocus || bar.host.panel === "controls" ? Qt.alpha(bar.host.ink, 0.11) : "transparent"
            }
            contentItem: Item {
                Row {
                    anchors.centerIn: parent
                    spacing: bar.tiny ? 8 : 15
                    Image {
                        width: 19; height: width; sourceSize: Qt.size(48,48)
                        source: bar.host.glyph(SevenSystem.desktopWifi === 1 ? "wifi" : SevenSystem.desktopWifi < 0 ? "network" : "wifiOff")
                    }
                    Image {
                        width: 19; height: width; sourceSize: Qt.size(48,48)
                        source: bar.host.glyph(SevenSystem.desktopMuted || SevenSystem.desktopVolume <= 0 ? "mute" : "sound")
                    }
                }
            }
        }
        AbstractButton {
            id: clock
            width: bar.tiny ? 55 : 86; height: bar.tile - 8
            hoverEnabled: true
            Accessible.name: "Calendário"
            onClicked: bar.host.toggle("calendar")
            background: Rectangle {
                radius: 11
                color: clock.hovered || clock.visualFocus || bar.host.panel === "calendar" ? Qt.alpha(bar.host.ink, 0.11) : "transparent"
            }
            contentItem: Item {
                Column {
                    anchors.centerIn: parent
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: bar.host.locale.toString(bar.host.now, !bar.tiny && SevenSystem.regionalLocale === "en_US" ? "h:mm AP" : "HH:mm")
                        color: bar.host.ink; font.pixelSize: 14; font.weight: Font.DemiBold
                    }
                    Text {
                        visible: !bar.tiny
                        text: bar.host.locale.toString(bar.host.now, SevenSystem.regionalLocale === "en_US" ? "MM/dd/yyyy" : "dd/MM/yyyy")
                        color: bar.host.muted; font.pixelSize: 12
                    }
                }
            }
        }
        AbstractButton {
            width: 12; height: bar.tile - 8
            Accessible.name: "Mostrar área de trabalho"
            hoverEnabled: true
            onClicked: bar.host.showDesktop()
            contentItem: Item { Rectangle { anchors.centerIn: parent; width: 3; height: 24; radius: 2; color: parent.parent.hovered ? bar.host.accent : Qt.alpha(bar.host.ink, 0.25) } }
        }
    }
}
