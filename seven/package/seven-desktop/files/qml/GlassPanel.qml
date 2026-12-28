import QtQuick

Rectangle {
    id: panel
    property bool floating: true
    radius: 26
    color: SevenSystem.lightTheme ? "#f5f8ff" : "#10182d"
    gradient: Gradient {
        GradientStop { position: 0; color: SevenSystem.lightTheme ? "#f2ffffff" : "#f01c2b49" }
        GradientStop { position: 1; color: SevenSystem.lightTheme ? "#f5e9effb" : "#fa0c1226" }
    }
    border.color: SevenSystem.lightTheme ? "#dbffffff" : "#52c1dafa"
    visible: opacity > 0
    transformOrigin: Item.Bottom
    scale: floating ? 0.97 + opacity * 0.03 : 1
    Behavior on opacity { NumberAnimation { duration: 165; easing.type: Easing.OutCubic } }
    Repeater {
        model: panel.floating ? 4 : 0
        delegate: Rectangle {
            required property int index
            z: -1
            x: -2 * index - 1
            y: 2 + index
            width: panel.width - 2 * x
            height: panel.height - 2 * x
            radius: panel.radius - x
            color: "#10030b19"
        }
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: mouse => mouse.accepted = true
    }
}
