import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    width: 890
    height: 580
    minimumWidth: 590
    minimumHeight: 380
    visible: true
    title: "Arquivos"
    color: light ? "#f7f9fc" : "#0f172b"

    readonly property bool light: SevenSystem.lightTheme
    readonly property color accent: SevenSystem.accent
    readonly property color ink: light ? "#172338" : "#f4f7ff"
    readonly property color muted: light ? "#51627b" : "#b6c5e0"
    readonly property color line: light ? "#d9e1ed" : "#324467"
    readonly property color surface: light ? "#ffffff" : "#192640"
    readonly property color selection: Qt.alpha(accent, light ? 0.24 : 0.15)
    readonly property bool compact: width < 730
    property bool searching: false
    property bool listMode: false
    readonly property bool windowsSelected: !!grid.currentItem && !grid.currentItem.isDirectory
        && ["exe", "msi"].includes(grid.currentItem.extension)

    function icon(name) {
        const fullColor = name.startsWith("seven-") || name === "folder" || name === "file"
        return "qrc:/seven/icons/" + name + (light && !fullColor ? "-dark" : "") + ".svg"
    }
    function sizeText(bytes) {
        if (bytes < 1024) return bytes + " B"
        const order = Math.min(4, Math.floor(Math.log(bytes) / Math.log(1024)))
        return (bytes / Math.pow(1024, order)).toLocaleString(Qt.locale("pt_BR"), "f", 1)
                + " " + ["B", "KB", "MB", "GB", "TB"][order]
    }
    function edit(search) {
        searching = search
        if (!search) SevenFiles.filter = ""
        location.text = search ? SevenFiles.filter : SevenFiles.currentPath
        location.forceActiveFocus()
        location.selectAll()
    }
    function resetLocation() {
        searching = false
        SevenFiles.filter = ""
        location.text = SevenFiles.currentPath
        grid.forceActiveFocus()
    }
    function notify(message) {
        notice.text = message
        dismiss.restart()
    }
    function openCurrent() {
        if (!grid.currentItem) return
        const name = grid.currentItem.name
        const folder = grid.currentItem.isDirectory
        if (SevenFiles.activate(grid.currentIndex) && !folder) notify("Abrindo " + name + "…")
    }
    function openCompatible() {
        if (windowsSelected && SevenFiles.openCompatible(grid.currentIndex))
            notify("Abrindo com Wine em X11, com renderização por software…")
    }
    function openKey(modifiers) {
        if (windowsSelected && modifiers & Qt.ShiftModifier) openCompatible()
        else openCurrent()
    }
    function refresh() {
        SevenFiles.refresh()
        notify("Pasta atualizada")
    }

    Shortcut { sequence: "Ctrl+L"; onActivated: root.edit(false) }
    Shortcut { sequence: "Ctrl+F"; onActivated: root.edit(true) }
    Shortcut { sequence: "Ctrl+1"; onActivated: root.listMode = false }
    Shortcut { sequence: "Ctrl+2"; onActivated: root.listMode = true }
    Shortcut { sequence: "Alt+Left"; onActivated: SevenFiles.back() }
    Shortcut { sequence: "Alt+Right"; onActivated: SevenFiles.forward() }
    Shortcut { sequence: "Alt+Up"; onActivated: SevenFiles.up() }
    Shortcut { sequence: "Alt+Home"; onActivated: SevenFiles.home() }
    Shortcut { sequence: "F5"; onActivated: root.refresh() }
    Shortcut { sequence: "Escape"; onActivated: root.resetLocation() }

    component Caption: Text {
        color: root.ink
        textFormat: Text.PlainText
        font.family: "Cantarell"
        font.pixelSize: 14
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component ActionButton: AbstractButton {
        id: action
        required property string glyph
        property bool selected: false
        property bool sidebar: false
        implicitWidth: 34
        implicitHeight: 34
        opacity: enabled ? 1 : 0.35
        hoverEnabled: true
        ToolTip.visible: hovered && (!sidebar || caption.truncated)
        ToolTip.delay: 450
        ToolTip.text: text
        background: Rectangle {
            color: action.selected || action.down ? root.selection : action.hovered ? root.surface : "transparent"
            border.color: action.visualFocus ? root.accent : "transparent"
            radius: 8
        }
        contentItem: RowLayout {
            spacing: 9
            Image {
                source: root.icon(action.glyph)
                sourceSize: Qt.size(40, 40)
                Layout.preferredWidth: 18
                Layout.preferredHeight: 18
                Layout.leftMargin: action.sidebar ? 10 : 0
                Layout.alignment: Qt.AlignCenter
            }
            Caption {
                id: caption
                visible: action.sidebar
                Layout.fillWidth: true
                Layout.rightMargin: 6
                text: action.text
                font.weight: action.selected ? Font.DemiBold : Font.Normal
            }
        }
    }

    Rectangle {
        id: side
        width: Math.max(153, Math.min(196, root.width * 0.218))
        height: parent.height
        color: root.light ? "#edf2f9" : "#0a1122"
        Rectangle { anchors.right: parent.right; height: parent.height; width: 1; color: root.line }
        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 10
            spacing: 4
            RowLayout {
                Layout.leftMargin: 7
                Layout.preferredHeight: 46
                spacing: 9
                Image {
                    source: root.icon("seven-files")
                    sourceSize: Qt.size(72, 72)
                    Layout.preferredWidth: 32
                    Layout.preferredHeight: 32
                }
                Caption { text: root.title; font.pixelSize: 19; font.bold: true }
            }
            Caption {
                Layout.leftMargin: 10
                Layout.topMargin: 9
                text: "LOCAIS"
                font.pixelSize: 11
                font.letterSpacing: 1.1
                font.bold: true
                color: root.muted
            }
            ActionButton {
                Layout.fillWidth: true
                sidebar: true
                glyph: "home"
                text: "Início"
                selected: SevenFiles.currentPath === SevenSystem.account
                onClicked: SevenFiles.home()
            }
            ActionButton {
                Layout.fillWidth: true
                sidebar: true
                glyph: "drive"
                text: "Sistema"
                selected: SevenFiles.currentPath === "/"
                onClicked: SevenFiles.setPath("/")
            }
            Caption {
                visible: folders.count > 0
                Layout.leftMargin: 10
                Layout.topMargin: 15
                text: "PASTAS"
                font.pixelSize: 11
                font.letterSpacing: 1.1
                font.bold: true
                color: root.muted
            }
            ListView {
                id: folders
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 2
                model: SevenFiles.homeFolders
                ScrollBar.vertical: ScrollBar {}
                delegate: ActionButton {
                    required property string modelData
                    readonly property string path: SevenSystem.account + "/" + modelData
                    width: folders.width
                    sidebar: true
                    glyph: "folder"
                    text: modelData
                    selected: SevenFiles.currentPath === path
                    onClicked: SevenFiles.setPath(path)
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: side.width
        spacing: 0
        RowLayout {
            Layout.fillWidth: true
            Layout.margins: root.compact ? 8 : 12
            spacing: root.compact ? 2 : 5
            ActionButton { text: "Voltar  ·  Alt+←"; glyph: "back"; enabled: SevenFiles.canGoBack; onClicked: SevenFiles.back() }
            ActionButton { text: "Avançar  ·  Alt+→"; glyph: "forward"; enabled: SevenFiles.canGoForward; onClicked: SevenFiles.forward() }
            ActionButton { text: "Pasta superior  ·  Alt+↑"; glyph: "up"; enabled: SevenFiles.currentPath !== "/"; onClicked: SevenFiles.up() }
            TextField {
                id: location
                Layout.fillWidth: true
                Layout.minimumWidth: 90
                Layout.preferredHeight: 36
                leftPadding: 12
                rightPadding: 12
                text: SevenFiles.currentPath
                placeholderText: "Buscar nesta pasta"
                Accessible.name: root.searching ? placeholderText : "Caminho da pasta"
                placeholderTextColor: root.muted
                color: activeFocus || root.searching ? root.ink : "transparent"
                selectionColor: root.accent
                selectedTextColor: "#0a1122"
                font.family: "Cantarell"
                font.pixelSize: 14
                selectByMouse: true
                background: Rectangle {
                    radius: 9
                    color: root.surface
                    border.color: location.activeFocus ? root.accent : root.line
                }
                Caption {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    visible: !location.activeFocus && !root.searching
                    text: SevenFiles.currentPath
                    elide: Text.ElideMiddle
                }
                onTextEdited: if (root.searching) SevenFiles.filter = text
                onActiveFocusChanged: if (!activeFocus && !root.searching) text = SevenFiles.currentPath
                onAccepted: {
                    if (root.searching) grid.forceActiveFocus()
                    else SevenFiles.setPath(text)
                }
                Keys.onDownPressed: grid.forceActiveFocus()
            }
            ActionButton {
                text: root.searching ? "Fechar pesquisa  ·  Esc" : "Buscar na pasta  ·  Ctrl+F"
                glyph: root.searching ? "close" : "search"
                selected: root.searching
                onClicked: root.searching ? root.resetLocation() : root.edit(true)
            }
            ActionButton { text: "Atualizar  ·  F5"; glyph: "reload"; onClicked: root.refresh() }
            Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 20; color: root.line }
            ActionButton {
                text: root.listMode ? "Exibir em grade  ·  Ctrl+1" : "Exibir em lista  ·  Ctrl+2"
                glyph: root.listMode ? "grid" : "list"
                onClicked: root.listMode = !root.listMode
            }
        }
        Rectangle { Layout.fillWidth: true; height: 1; color: root.line }
        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: 10
            cellWidth: root.listMode ? width - 9 : (width - 9) / Math.max(1, Math.floor((width - 9) / 119))
            cellHeight: root.listMode ? 48 : 114
            clip: true
            focus: true
            model: SevenFiles
            keyNavigationWraps: false
            ScrollBar.vertical: ScrollBar {}
            Keys.onReturnPressed: event => root.openKey(event.modifiers)
            Keys.onEnterPressed: event => root.openKey(event.modifiers)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Backspace) {
                    SevenFiles.up()
                    event.accepted = true
                }
            }

            delegate: Item {
                id: entry
                required property int index
                required property string name
                required property bool isDirectory
                required property string extension
                required property var size
                required property date modified
                readonly property bool selected: GridView.isCurrentItem
                readonly property string glyph: isDirectory ? "folder" : extension === "url" ? "seven-browser"
                    : extension === "apk" ? "seven-android"
                    : extension === "eml" ? "seven-mail"
                    : ["exe", "msi"].includes(extension) ? "windows"
                    : ["png", "jpg", "jpeg", "webp", "svg"].includes(extension) ? "image" : "file"
                width: grid.cellWidth
                height: grid.cellHeight
                Accessible.role: Accessible.ListItem
                Accessible.name: name
                Accessible.selected: selected
                Accessible.onPressAction: SevenFiles.activate(index)
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 3
                    radius: 10
                    color: entry.selected ? root.selection : pointer.containsMouse ? root.surface : "transparent"
                    border.color: entry.selected && grid.activeFocus ? root.accent : "transparent"
                }
                Image {
                    x: root.listMode ? 13 : (parent.width - width) / 2
                    y: root.listMode ? 10 : 14
                    width: root.listMode ? 28 : 50
                    height: width
                    sourceSize: Qt.size(112, 112)
                    source: root.icon(entry.glyph)
                }
                Caption {
                    id: fileName
                    text: entry.name
                    x: root.listMode ? 55 : 10
                    y: root.listMode ? 0 : 66
                    width: root.listMode ? parent.width - x - (date.visible ? 230 : 94) : parent.width - 20
                    height: root.listMode ? parent.height : 40
                    horizontalAlignment: root.listMode ? Text.AlignLeft : Text.AlignHCenter
                    maximumLineCount: root.listMode ? 1 : 2
                    wrapMode: root.listMode ? Text.NoWrap : Text.Wrap
                    elide: root.listMode ? Text.ElideMiddle : Text.ElideRight
                    font.pixelSize: root.listMode ? 14 : 13
                }
                Caption {
                    id: date
                    visible: root.listMode && !root.compact
                    anchors.right: parent.right
                    anchors.rightMargin: 100
                    height: parent.height
                    text: visible ? Qt.formatDateTime(entry.modified, "dd/MM/yyyy  HH:mm") : ""
                    color: root.muted
                    font.pixelSize: 12
                }
                Caption {
                    visible: root.listMode
                    anchors.right: parent.right
                    anchors.rightMargin: 14
                    height: parent.height
                    text: entry.isDirectory ? "Pasta" : root.sizeText(entry.size)
                    color: root.muted
                    font.pixelSize: 12
                }
                MouseArea {
                    id: pointer
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: {
                        grid.currentIndex = entry.index
                        grid.forceActiveFocus()
                    }
                    onDoubleClicked: root.openCurrent()
                    ToolTip.visible: containsMouse && fileName.truncated
                    ToolTip.delay: 500
                    ToolTip.text: entry.name
                }
            }

            Column {
                anchors.centerIn: parent
                visible: grid.count === 0
                spacing: 9
                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    source: root.icon(SevenFiles.filter ? "search" : "folder")
                    sourceSize: Qt.size(112, 112)
                    width: 56; height: 56
                    opacity: 0.8
                }
                Caption {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: SevenFiles.filter ? "Nenhum resultado" : "Esta pasta está vazia"
                    font.pixelSize: 18
                    font.bold: true
                }
                Caption {
                    text: SevenFiles.filter ? "Tente outro nome ou pressione Esc para sair da busca."
                                             : "Os arquivos salvos aqui aparecerão nesta pasta."
                    color: root.muted
                    font.pixelSize: 13
                }
            }
        }
        Rectangle { Layout.fillWidth: true; height: 1; color: root.line }
        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 18
            Layout.rightMargin: 18
            Layout.preferredHeight: root.windowsSelected ? 43 : 35
            Caption {
                text: root.windowsSelected ? "X11 por software  ·  Shift+Enter"
                    : grid.count === 1 ? "1 item" : grid.count + " itens"
                color: root.muted; font.pixelSize: 12
            }
            Caption {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                text: grid.currentItem ? grid.currentItem.name +
                    (grid.currentItem.isDirectory ? "" : "   ·   " + root.sizeText(grid.currentItem.size)) : ""
                color: root.muted
                font.pixelSize: 12
            }
            ActionButton {
                objectName: "wineCompatibility"
                visible: root.windowsSelected
                sidebar: true
                selected: true
                glyph: "windows"
                implicitWidth: root.compact ? 166 : 216
                text: root.compact ? "Modo compatível" : "Abrir em modo compatível"
                Accessible.description: "Abrir com Wine em X11 e renderização por software. Shift+Enter."
                onClicked: root.openCompatible()
            }
        }
    }

    Connections {
        target: SevenFiles
        function onError(message) { root.notify(message) }
        function onCurrentPathChanged() {
            dismiss.stop()
            root.resetLocation()
            grid.positionViewAtBeginning()
        }
    }

    Rectangle {
        visible: dismiss.running
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 14
        width: Math.min(root.width - 50, notice.implicitWidth + 36)
        height: notice.height + 22
        radius: 10
        color: root.surface
        border.color: root.accent
        Caption {
            id: notice
            anchors.centerIn: parent
            width: parent.width - 36
            wrapMode: Text.Wrap
            maximumLineCount: 4
        }
    }
    Timer { id: dismiss; interval: 4000 }
}
