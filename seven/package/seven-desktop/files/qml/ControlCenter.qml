import QtQuick
import QtQuick.Controls

GlassPanel {
    id: center
    required property var host
    width: Math.min(386, host.width - 20)
    height: 390
    enabled: host.panel === "controls"
    Text {
        x: 22; y: 21
        text: "Controles rápidos"
        font.pixelSize: 19; font.weight: Font.DemiBold
        color: center.host.ink
    }
    SidebarButton {
        x: parent.width - 94; y: 15
        hint: "Seven Guard"
        onClicked: center.host.launch("seven-guard")
        contentItem: Image {
            source: center.host.icon("seven-guard")
            fillMode: Image.PreserveAspectFit
            sourceSize: Qt.size(48,48)
        }
    }
    SidebarButton {
        x: parent.width - 53; y: 15
        glyph: "system"; hint: "Abrir Configurações"
        onClicked: center.host.launch("seven-settings")
    }
    Row {
        x: 18; y: 67; spacing: 10
        Repeater {
            model: ["wifi", "theme"]
            delegate: AbstractButton {
                id: control
                required property string modelData
                readonly property bool wifi: modelData === "wifi"
                readonly property bool active: wifi ? SevenSystem.desktopWifi === 1 : !center.host.light
                enabled: !wifi || SevenSystem.desktopWifi >= 0
                hoverEnabled: true
                width: (center.width - 46) / 2
                height: 75
                text: wifi ? "Wi-Fi" : "Tema"
                background: Rectangle {
                    radius: 16
                    color: control.active ? center.host.accent : center.host.card
                    border.color: control.hovered || control.visualFocus ? center.host.ink : "transparent"
                }
                contentItem: Item {
                    Image {
                        x: 15; width: 23; height: width; sourceSize: Qt.size(46,46)
                        anchors.verticalCenter: parent.verticalCenter
                        source: "qrc:/seven/icons/" + (control.wifi ? (control.active ? "wifi" : "wifiOff") : (control.active ? "moon" : "sun"))
                                + (control.active || center.host.light ? "-dark" : "") + ".svg"
                    }
                    Column {
                        x: 50; spacing: 1
                        anchors.verticalCenter: parent.verticalCenter
                        Text { text: control.text; color: control.active ? "#102338" : center.host.ink; font.pixelSize: 15; font.weight: Font.DemiBold }
                        Text {
                            color: control.active ? "#1a394b" : center.host.muted
                            text: !control.wifi ? (center.host.light ? "Claro" : "Escuro")
                                : control.active ? "Ativado" : control.enabled ? "Desativado" : "Indisponível"
                            font.pixelSize: 13
                        }
                    }
                }
                onClicked: {
                    if (wifi) SevenSystem.toggleDesktopWifi()
                    else SevenSystem.lightTheme = !center.host.light
                }
            }
        }
    }
    Text {
        x: 22; y: 164
        color: center.host.ink; text: "Volume"; font.pixelSize: 15; font.weight: Font.DemiBold
    }
    Text {
        anchors.right: parent.right; anchors.rightMargin: 22; y: 164
        color: center.host.muted; font.pixelSize: 14
        text: !volume.enabled ? "Saída indisponível" : SevenSystem.desktopMuted ? "Silenciado" : Math.round(volume.value) + "%"
    }
    SidebarButton {
        x: 13; y: 189
        enabled: volume.enabled
        glyph: SevenSystem.desktopMuted || SevenSystem.desktopVolume <= 0 ? "mute" : "sound"
        hint: SevenSystem.desktopMuted ? "Ativar som" : "Silenciar"
        onClicked: SevenSystem.toggleMute()
    }
    Slider {
        id: volume
        x: 60; y: 190; height: 34; width: parent.width - 82
        from: 0; to: 100; stepSize: 1
        value: Math.max(0, SevenSystem.desktopVolume)
        enabled: SevenSystem.desktopVolume >= 0
        Accessible.name: "Volume"
        onMoved: SevenSystem.setDesktopVolume(Math.round(value))
        background: Rectangle {
            x: volume.leftPadding; width: volume.availableWidth
            y: (volume.height - height) / 2; height: 6; radius: 3
            color: center.host.edge
            Rectangle { width: volume.visualPosition * parent.width; height: parent.height; radius: 3; color: center.host.accent }
        }
        handle: Rectangle {
            width: 16; height: 16; radius: 8
            x: volume.leftPadding + volume.visualPosition * (volume.availableWidth - width)
            y: (volume.height - height) / 2
            color: volume.enabled ? center.host.ink : center.host.muted
        }
    }
    Rectangle { x: 18; y: 244; width: parent.width - 36; height: 1; color: center.host.edge }
    Text {
        x: 22; y: 262
        color: center.host.ink; text: "Desempenho"; font.pixelSize: 15; font.weight: Font.DemiBold
    }
    SidebarButton {
        anchors.right: parent.right; anchors.rightMargin: 14; y: 254
        glyph: "chevron"; text: "Monitor"; iconSize: 14
        onClicked: center.host.launch("seven-monitor")
    }
    Row {
        x: 18; y: 297; spacing: 8
        readonly property int itemWidth: Math.floor((center.width - 52) / 3)
        MetricCard { width: parent.itemWidth; height: 74; title: "CPU"; value: SevenSystem.cpuPercent; tint: "#3798f7" }
        MetricCard { width: parent.itemWidth; height: 74; title: "Memória"; value: SevenSystem.memoryPercent; tint: "#9c7afa" }
        MetricCard { width: parent.itemWidth; height: 74; title: "Disco"; value: SevenSystem.diskPercent; tint: "#2cc4ab" }
    }
}
