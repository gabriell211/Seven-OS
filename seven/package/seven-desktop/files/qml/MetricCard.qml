import QtQuick

Rectangle {
    id: card
    required property string title
    required property real value
    required property color tint
    radius: 12
    color: SevenSystem.lightTheme ? "#e5ecf6" : "#1a273b"
    Text {
        x: 12; y: 9
        text: card.title
        color: SevenSystem.lightTheme ? "#445871" : "#c0cede"
        font.pixelSize: 12
    }
    Text {
        x: 12; y: 26
        text: Math.round(card.value) + "%"
        color: SevenSystem.lightTheme ? "#192c46" : "#f6f8ff"
        font.pixelSize: 20
        font.weight: Font.DemiBold
    }
    Rectangle {
        x: 12; y: parent.height - 13
        height: 4; width: parent.width - 24
        radius: 2
        color: Qt.alpha(card.tint, 0.21)
        Rectangle {
            width: parent.width * Math.max(0, Math.min(100, card.value)) / 100
            height: parent.height
            radius: 2
            color: card.tint
            Behavior on width { NumberAnimation { duration: 220 } }
        }
    }
}
