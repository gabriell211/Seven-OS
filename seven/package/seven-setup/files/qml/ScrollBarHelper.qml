import QtQuick
Rectangle {
    required property Flickable view
    parent: view
    x: view.width - 4
    y: view.visibleArea.yPosition * view.height
    width: 4; radius: 2; height: view.visibleArea.heightRatio * view.height
    visible: height < view.height
    color: "#778ca8"
}
