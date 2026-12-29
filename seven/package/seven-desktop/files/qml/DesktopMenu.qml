import QtQuick

GlassPanel {
    id: menu
    required property var host
    required property bool opened
    required property string title
    required property url artwork
    property point origin: Qt.point(0, -1)
    readonly property bool docked: origin.y < 0
    default property alias entries: menuRows.data
    width: Math.min(host.compact ? 272 : 300, host.width - 2 * host.gap)
    height: menuRows.implicitHeight + 20
    x: {
        const edge = host.width - width - host.gap
        const pointerX = origin.x + 6 <= edge ? origin.x + 6 : origin.x - width - 6
        return Math.max(host.gap, Math.min(edge, docked ? Math.round(origin.x - width / 2) : pointerX))
    }
    y: docked ? host.floorY - height : Math.max(host.gap, Math.min(origin.y - 6, host.floorY - height))
    radius: 20
    opacity: opened ? 1 : 0
    enabled: opened
    Accessible.role: Accessible.PopupMenu
    Accessible.name: title

    Column {
        id: menuRows
        readonly property bool compact: menu.host.compact
        x: 10; y: 10
        width: parent.width - 20
        spacing: compact ? 2 : 3
        Row {
            spacing: 12
            leftPadding: 11
            height: menuRows.compact ? 38 : 45
            Image {
                anchors.verticalCenter: parent.verticalCenter
                source: menu.artwork
                width: menuRows.compact ? 26 : 32; height: width
                sourceSize: Qt.size(72, 72)
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: menuRows.width - 66
                text: menu.title
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: menu.host.ink
                font.pixelSize: 16; font.weight: Font.DemiBold
            }
        }
        Rectangle { x: 8; width: parent.width - 16; height: 1; color: menu.host.edge }
    }
}
