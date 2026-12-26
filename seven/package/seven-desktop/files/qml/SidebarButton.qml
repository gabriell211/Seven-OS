import QtQuick
import QtQuick.Controls

AbstractButton {
    id: button
    property string glyph
    property string hint
    property bool selected: false
    property bool solid: false
    property bool danger: false
    property int iconSize: 18
    readonly property bool darkInk: solid || SevenSystem.lightTheme
    readonly property color ink: darkInk ? "#1a2c43" : "#eef5ff"
    implicitHeight: 36
    implicitWidth: content.implicitWidth + (text ? 28 : 18)
    hoverEnabled: true
    Accessible.name: text || hint
    ToolTip.text: hint
    ToolTip.visible: hint && hovered && !pressed
    ToolTip.delay: 650
    background: Rectangle {
        radius: Math.min(height / 2, 11)
        color: button.danger && (button.hovered || button.down) ? "#df445c"
             : button.solid ? SevenSystem.accent
             : button.selected ? Qt.alpha(SevenSystem.accent, 0.19)
             : button.down ? Qt.alpha(button.ink, 0.17)
             : button.hovered || button.visualFocus ? Qt.alpha(button.ink, 0.11) : "transparent"
        border.color: button.visualFocus ? SevenSystem.accent : "transparent"
        Behavior on color { ColorAnimation { duration: 85 } }
    }
    contentItem: Item {
        Row {
            id: content
            anchors.centerIn: parent
            spacing: 8
            Image {
                anchors.verticalCenter: parent.verticalCenter
                width: button.iconSize
                height: width
                sourceSize: Qt.size(48, 48)
                visible: button.glyph !== ""
                source: visible ? "qrc:/seven/icons/" + button.glyph
                        + (button.darkInk && !(button.danger && button.hovered) ? "-dark" : "") + ".svg" : ""
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: button.text !== ""
                text: button.text
                color: button.ink
                font.pixelSize: 14
                font.weight: Font.DemiBold
                textFormat: Text.PlainText
            }
        }
    }
    opacity: enabled ? 1 : 0.45
}
