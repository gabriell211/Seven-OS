import QtQuick
import QtQuick.Controls

GlassPanel {
    id: calendar
    required property var host
    property int offset: 0
    readonly property date month: new Date(host.now.getFullYear(), host.now.getMonth() + offset, 1)
    width: 358; height: 380
    enabled: host.panel === "calendar"
    Text {
        x: 22; y: 24
        text: calendar.host.titleCase(calendar.host.locale.toString(calendar.month, "MMMM yyyy"))
        color: calendar.host.ink
        font.pixelSize: 19; font.weight: Font.DemiBold
    }
    Row {
        anchors.right: parent.right; anchors.rightMargin: 15; y: 18
        SidebarButton { glyph: "back"; hint: "Mês anterior"; onClicked: calendar.offset-- }
        SidebarButton { glyph: "forward"; hint: "Próximo mês"; onClicked: calendar.offset++ }
    }
    Grid {
        x: 18; y: 67
        columns: 7
        Repeater {
            model: [0, 1, 2, 3, 4, 5, 6]
            delegate: Text {
                required property int modelData
                width: 46; height: 30
                text: calendar.host.titleCase(calendar.host.locale.dayName(modelData, Locale.ShortFormat).replace(".", ""))
                color: calendar.host.muted
                font.pixelSize: 13
                horizontalAlignment: Text.AlignHCenter
            }
        }
        Repeater {
            model: 42
            delegate: Item {
                required property int index
                width: 46; height: 38
                readonly property date day: new Date(calendar.month.getFullYear(), calendar.month.getMonth(),
                                                   index + 1 - calendar.month.getDay())
                readonly property bool today: day.toDateString() === calendar.host.now.toDateString()
                Rectangle {
                    width: 34; height: width; radius: width/2
                    anchors.centerIn: parent
                    color: parent.today ? calendar.host.accent : "transparent"
                }
                Text {
                    anchors.centerIn: parent
                    text: parent.day.getDate()
                    color: parent.today ? "#102338" : calendar.host.ink
                    opacity: parent.day.getMonth() === calendar.month.getMonth() ? 1 : 0.34
                    font.pixelSize: 15
                    font.weight: parent.today ? Font.Bold : Font.Normal
                }
            }
        }
    }
    SidebarButton { y: 332; anchors.horizontalCenter: parent.horizontalCenter; text: "Hoje"; glyph: "calendar"; onClicked: calendar.offset = 0 }
}
