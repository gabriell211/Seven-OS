import QtQuick
import QtQuick.Controls

AbstractButton {
    id: entry
    property string glyph
    property url artwork
    property bool danger: false
    property bool branch: false
    property bool highlighted: false
    property bool chosen: false
    property string shortcutText
    readonly property bool light: SevenSystem.lightTheme
    readonly property color ink: light ? "#17273c" : "#f4f7ff"
    readonly property color muted: light ? "#52637a" : "#b7c5dd"
    readonly property string suffix: (light ? "-dark" : "") + ".svg"
    width: parent.width
    height: parent.compact ? 34 : 39
    hoverEnabled: true
    Accessible.role: checkable ? Accessible.CheckBox : Accessible.MenuItem
    Accessible.name: text
    opacity: enabled ? 1 : 0.5
    background: Rectangle {
        radius: 11
        color: entry.down || entry.highlighted ? Qt.alpha(SevenSystem.accent, 0.20)
             : entry.hovered || entry.visualFocus ? Qt.alpha(entry.ink, 0.10) : "transparent"
        border.color: entry.visualFocus ? SevenSystem.accent : "transparent"
        Behavior on color { ColorAnimation { duration: 80 } }
    }
    contentItem: Item {
        Image {
            x: 12; width: entry.artwork.toString() ? 23 : 18; height: width
            anchors.verticalCenter: parent.verticalCenter
            sourceSize: Qt.size(54, 54)
            source: entry.artwork.toString() || (entry.glyph ? "qrc:/seven/icons/" + entry.glyph
                    + (entry.glyph === "folder" || entry.glyph === "file" ? ".svg" : entry.suffix) : "")
        }
        Text {
            x: entry.glyph || entry.artwork.toString() ? 42 : 11
            width: parent.width - x - (entry.checkable ? 51 : entry.shortcutText ? hint.width + 15
                                      : entry.chosen || entry.branch ? 33 : 8)
            anchors.verticalCenter: parent.verticalCenter
            text: entry.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: entry.danger ? (entry.light ? "#ac2648" : "#ff99af") : entry.ink
            font.pixelSize: 14; font.weight: Font.Medium
        }
        Text {
            id: hint
            anchors.right: parent.right; anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            text: entry.shortcutText
            color: entry.muted
            font.pixelSize: 12
        }
        Image {
            visible: entry.branch || entry.chosen
            anchors.right: parent.right; anchors.rightMargin: 11
            anchors.verticalCenter: parent.verticalCenter
            width: 16; height: width
            sourceSize: Qt.size(36, 36)
            source: visible ? "qrc:/seven/icons/" + (entry.branch ? "chevron" : "check") + entry.suffix : ""
        }
        Rectangle {
            visible: entry.checkable
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right; anchors.rightMargin: 11
            width: 33; height: 19; radius: 10
            color: entry.checked ? SevenSystem.accent : Qt.alpha(entry.muted, 0.25)
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                x: entry.checked ? parent.width - width - 3 : 3
                width: 13; height: 13; radius: width / 2
                color: entry.checked ? "#10213a" : entry.ink
                Behavior on x { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
            }
        }
    }
}
