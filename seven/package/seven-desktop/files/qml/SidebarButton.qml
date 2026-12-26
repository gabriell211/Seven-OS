import QtQuick
import QtQuick.Controls

Button {
    id: control

    property string glyph: ""
    property url imageSource: ""
    property bool selected: false

    implicitHeight: 44
    implicitWidth: 146

    background: Rectangle {
        radius: 9
        color: control.selected
            ? "#155ee9"
            : control.hovered
                ? "#152447"
                : "transparent"
        border.width: control.selected ? 1 : 0
        border.color: "#2993ff"
    }

    contentItem: Row {
        spacing: 12

        Image {
            visible: control.imageSource.toString() !== ""
            width: 24
            height: 24
            source: control.imageSource
            sourceSize: Qt.size(48, 48)
            anchors.verticalCenter: parent.verticalCenter
        }

        Text {
            visible: control.imageSource.toString() === ""
            width: 24
            text: control.glyph
            color: control.selected ? "#dff0ff" : "#8ebaff"
            font.pixelSize: 18
            horizontalAlignment: Text.AlignHCenter
            anchors.verticalCenter: parent.verticalCenter
        }

        Text {
            width: control.availableWidth - 36
            text: control.text
            color: "#f3f7ff"
            font.pixelSize: 13
            elide: Text.ElideRight
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
