pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

FocusScope {
    id: layer
    required property var host
    property real clockBottom: host.gap
    property real clockRight: 0
    property var entries: []
    property int page: 0
    property string menuId: ""
    readonly property int size: SevenSystem.desktopIconSize
    readonly property int cellWidth: size + 64
    readonly property int cellHeight: size + 48
    readonly property int gutter: host.compact ? 5 : 9
    readonly property int stepX: cellWidth + gutter
    readonly property int stepY: cellHeight + gutter
    readonly property int margin: host.gap
    readonly property var layout: {
        const full = arrange(height)
        return full.pages > 1 ? arrange(height - 38) : full
    }
    visible: SevenSystem.showShortcuts
    clip: true
    onLayoutChanged: if (page >= layout.pages) page = layout.pages - 1
    Component.onCompleted: reload()
    Connections {
        target: SevenSystem
        function onDesktopItemsChanged() { Qt.callLater(layer.reload) }
        function onDesktopLayoutChanged() { Qt.callLater(layer.reload) }
    }

    function reload() {
        entries = SevenSystem.desktopItems()
    }
    function artwork(item) {
        if (item.app) return host.icon(item.app)
        const suffix = item.name.split(".").pop().toLowerCase()
        let icon = "file"
        if (item.kind === "folder") icon = "folder"
        else if (suffix === "apk") icon = "seven-android"
        else if (suffix === "eml") icon = "seven-mail"
        else if (suffix === "url") icon = "seven-browser"
        else if (["exe", "msi"].includes(suffix)) icon = "windows"
        else if (["png", "jpg", "jpeg", "webp", "svg"].includes(suffix)) icon = "image"
        return "qrc:/seven/icons/" + icon + ".svg"
    }
    function activate(item) {
        if (item.path) SevenSystem.openDesktopItem(item.path)
        else host.launch(item.app)
    }
    function context(item, x, y) {
        menuId = item.path || item.app
        if (item.path) host.fileMenu(item, x, y)
        else host.appMenu(item.app, null, x, y)
    }
    function bounded(x, y, bottom) {
        const left = Math.max(margin, Math.min(Math.round(x), width - cellWidth - margin))
        const top = Math.max(margin, Math.min(Math.round(y), bottom - cellHeight))
        if (left >= clockRight || top >= clockBottom) return Qt.point(left, top)
        if (clockBottom + cellHeight <= bottom && clockBottom - top <= clockRight - left)
            return Qt.point(left, clockBottom)
        if (clockRight + cellWidth + margin <= width) return Qt.point(clockRight, top)
        return Qt.point(left, clockBottom)
    }
    function freeAt(p, used) {
        return !used.some(other => Math.abs(p.x - other.x) < cellWidth && Math.abs(p.y - other.y) < cellHeight)
    }
    function nearest(point, slots, used) {
        let best = null
        let distance = Infinity
        for (const p of slots) {
            const dx = p.x - point.x, dy = p.y - point.y
            const d = dx * dx + dy * dy
            if (d < distance && freeAt(p, used)) {
                best = p
                distance = d
            }
        }
        return best
    }
    function arrange(bottom) {
        // Keep the clock's columns clear without wasting the rest of the screen.
        const slots = []
        for (let x = margin; x + cellWidth <= width - margin; x += stepX) {
            const top = x < clockRight ? Math.max(margin, clockBottom) : margin
            for (let y = top; y + cellHeight <= bottom; y += stepY) slots.push(Qt.point(x, y))
        }
        if (!slots.length) slots.push(Qt.point(margin, margin))
        const placed = [], used = []
        // Reserve user positions before filling open cells in the system's sort order.
        if (!SevenSystem.desktopAutoArrange) {
            for (let i = 0; i < entries.length && used.length < slots.length; ++i) {
                const entry = entries[i]
                if (entry.x < 0 || entry.y < 0) continue
                let point = bounded(entry.x, entry.y, bottom)
                if (SevenSystem.desktopSnapToGrid) point = nearest(point, slots, used)
                if (!point || !freeAt(point, used)) continue
                placed[i] = { point: point, page: 0 }
                used.push(point)
            }
        }
        const remaining = slots.filter(point => freeAt(point, used))
        let cursor = 0, lastPage = 0
        for (let index = 0; index < entries.length; ++index) {
            if (placed[index]) continue
            if (cursor < remaining.length) placed[index] = { point: remaining[cursor], page: 0 }
            else {
                const n = cursor - remaining.length
                lastPage = 1 + Math.floor(n / slots.length)
                placed[index] = { point: slots[n % slots.length], page: lastPage }
            }
            ++cursor
        }
        return { slots: slots, placed: placed, pages: lastPage + 1, bottom: bottom }
    }
    function dropped(index, point) {
        const item = entries[index]
        if (!item || SevenSystem.desktopAutoArrange) return
        const used = layout.placed.filter((p, i) => i !== index && p.page === page).map(p => p.point)
        const target = SevenSystem.desktopSnapToGrid ? nearest(point, layout.slots, used) : point
        if (target && freeAt(target, used))
            if (SevenSystem.moveDesktopItem(item.path || item.app, target.x, target.y)) Qt.callLater(layer.reload)
    }

    Repeater {
        model: layer.entries
        delegate: AbstractButton {
            id: tile
            required property var modelData
            required property int index
            readonly property var position: layer.layout.placed[index]
            readonly property string key: modelData.path || modelData.app
            readonly property bool shortcut: modelData.kind === "app" || modelData.kind === "shortcut"
            readonly property bool highlighted: layer.menuId === key && ["application", "file"].includes(layer.host.panel)
            objectName: modelData.path ? "desktop-item-" + modelData.name : "shortcut-" + modelData.app
            text: modelData.name || layer.host.label(modelData.app)
            visible: !!position && position.page === layer.page
            x: pointer.dragging ? pointer.location.x : position ? position.point.x : 0
            y: pointer.dragging ? pointer.location.y : position ? position.point.y : 0
            z: pointer.dragging ? 1 : 0
            width: layer.cellWidth; height: layer.cellHeight
            focusPolicy: Qt.StrongFocus
            Accessible.name: text
            onClicked: layer.activate(modelData)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) layer.activate(modelData)
                else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier)))
                    layer.context(modelData, x + width, y)
                else return
                event.accepted = true
            }
            background: Rectangle {
                radius: 13
                color: pointer.pressed ? "#560c213a" : tile.highlighted || tile.activeFocus || pointer.containsMouse
                     ? "#38c9edff" : "transparent"
                border.color: tile.visualFocus ? layer.host.accent : tile.highlighted || tile.activeFocus
                            ? "#80c9edff" : "transparent"
            }
            contentItem: Item {
                Image {
                    id: image
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 4; width: layer.size; height: width
                    source: layer.artwork(tile.modelData)
                    sourceSize: Qt.size(128, 128)
                    Rectangle {
                        visible: tile.modelData.kind === "shortcut"
                        x: -1; y: parent.height - height + 1
                        width: Math.round(layer.size * 0.32) + 3; height: width
                        radius: 5; color: "#173e73"; border.color: "#ccdffaff"
                        Image {
                            anchors.fill: parent; anchors.margins: 2
                            source: "qrc:/seven/icons/forward.svg"
                            rotation: -45
                        }
                    }
                }
                Text {
                    id: caption
                    x: 3; y: image.y + image.height + 3
                    width: parent.width - 6
                    text: tile.text; textFormat: Text.PlainText
                    wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: layer.size === 32 ? 12 : 13
                    font.weight: Font.DemiBold; color: "white"
                    style: Text.Outline; styleColor: "#99071626"
                }
            }
            MouseArea {
                id: pointer
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                hoverEnabled: true
                preventStealing: true
                property bool dragging: false
                property bool moved: false
                property point origin
                property point location
                onPressed: mouse => {
                    tile.forceActiveFocus(Qt.MouseFocusReason)
                    origin = Qt.point(mouse.x, mouse.y)
                    moved = false
                }
                onPositionChanged: mouse => {
                    if (!(pressedButtons & Qt.LeftButton)) return
                    const delta = Math.abs(mouse.x - origin.x) + Math.abs(mouse.y - origin.y)
                    if (!moved && delta < Qt.styleHints.startDragDistance) return
                    moved = true
                    if (SevenSystem.desktopAutoArrange) return
                    location = layer.bounded(tile.x + mouse.x - origin.x, tile.y + mouse.y - origin.y, layer.layout.bottom)
                    dragging = true
                }
                onReleased: {
                    if (dragging) layer.dropped(tile.index, location)
                    dragging = false
                }
                onCanceled: dragging = false
                onClicked: mouse => {
                    if (moved) return
                    if (mouse.button === Qt.RightButton)
                        layer.context(tile.modelData, tile.x + tile.width, tile.y)
                    else if (tile.shortcut) layer.activate(tile.modelData)
                }
                onDoubleClicked: mouse => {
                    if (!moved && mouse.button === Qt.LeftButton && !tile.shortcut) layer.activate(tile.modelData)
                }
            }
        }
    }

    Rectangle {
        visible: layer.layout.pages > 1
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        width: pages.implicitWidth + 18; height: 34
        radius: 17; color: "#aa0a1328"
        Row {
            id: pages
            anchors.centerIn: parent
            spacing: 5
            ToolButton {
                text: "‹"; Accessible.name: "Página anterior"
                enabled: layer.page > 0
                width: 32; height: 32
                onClicked: --layer.page
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: (layer.page + 1) + " / " + layer.layout.pages
                color: "white"; font.pixelSize: 13
            }
            ToolButton {
                text: "›"; Accessible.name: "Próxima página"
                enabled: layer.page + 1 < layer.layout.pages
                width: 32; height: 32
                onClicked: ++layer.page
            }
        }
    }
}
