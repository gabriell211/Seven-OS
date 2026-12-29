import QtQuick
import QtQuick.Controls

Item {
    id: layer
    required property var host
    property var item: null
    property string step: ""
    readonly property bool opened: host.panel === "file"
    readonly property bool folder: item && item.kind === "folder"
    readonly property bool validName: editor.text.trim().length > 0 && !editor.text.trim().startsWith(".")
                                      && !editor.text.includes("/")
    function openAt(entry, x, y) {
        if (!entry || !entry.path) return
        item = entry
        step = ""
        menu.origin = Qt.point(x, y)
        host.panel = "file"
        openButton.forceActiveFocus(Qt.PopupFocusReason)
    }
    function dismiss() {
        host.panel = ""
    }
    function run(action) {
        if (!opened || !item) return
        const value = action === "rename" ? editor.text.trim() : ""
        if (action === "rename" && !validName) return
        if (SevenSystem.desktopItemAction(item.path, action, value) || action !== "rename") dismiss()
        else editor.forceActiveFocus()
    }
    function startRename() {
        editor.text = item.name
        step = "rename"
        editor.forceActiveFocus()
        const dot = item.name.lastIndexOf(".")
        const keepExtension = dot > 0 && !folder && item.kind !== "shortcut"
        editor.select(0, keepExtension ? dot : item.name.length)
    }
    DesktopMenu {
        id: menu
        objectName: "desktopFileMenu"
        host: layer.host
        opened: layer.opened
        title: layer.item ? layer.item.name : ""
        artwork: layer.item && layer.item.app ? host.icon(layer.item.app)
            : layer.folder ? "qrc:/seven/icons/folder.svg" : "qrc:/seven/icons/file.svg"
        Keys.onEscapePressed: layer.dismiss()
        MenuAction {
            id: openButton
            objectName: "desktopFileOpen"
            visible: !layer.step
            glyph: "play"; text: "Abrir"
            onClicked: {
                const path = layer.item.path
                layer.dismiss()
                SevenSystem.openDesktopItem(path)
            }
        }
        MenuAction {
            objectName: "desktopFileLocation"
            visible: !layer.step
            glyph: "folder"; text: "Mostrar em Arquivos"
            onClicked: layer.run("files")
        }
        MenuAction {
            objectName: "desktopFileCopy"
            visible: !layer.step && !layer.folder
            glyph: "restore"; text: "Copiar"
            onClicked: layer.run("copy")
        }
        MenuAction {
            objectName: "desktopFileRename"
            visible: !layer.step
            glyph: "edit"; text: "Renomear"
            onClicked: layer.startRename()
        }
        MenuAction {
            objectName: "desktopFileTrash"
            visible: !layer.step
            glyph: "trash"; text: "Mover para a lixeira…"; danger: true
            onClicked: {
                layer.step = "trash"
                cancel.forceActiveFocus(Qt.PopupFocusReason)
            }
        }
        Text {
            visible: !!layer.step
            width: parent.width
            padding: 9
            wrapMode: Text.WordWrap
            color: layer.host.ink
            font.pixelSize: 14
            text: layer.step === "rename" ? "Novo nome"
                : layer.folder ? "Mover esta pasta e seu conteúdo para a lixeira?" : "Mover este item para a lixeira?"
        }
        TextField {
            id: editor
            objectName: "desktopFileName"
            visible: layer.step === "rename"
            width: parent.width
            height: 39
            maximumLength: 230
            font.pixelSize: 14
            color: layer.host.ink
            leftPadding: 10; rightPadding: 10
            Accessible.name: "Novo nome"
            selectByMouse: true
            selectionColor: layer.host.accent
            selectedTextColor: "#081426"
            background: Rectangle {
                radius: 9
                color: layer.host.card
                border.color: editor.activeFocus ? layer.host.accent : layer.host.edge
            }
            onAccepted: layer.run("rename")
            Keys.onEscapePressed: layer.dismiss()
        }
        MenuAction {
            objectName: "desktopFileSave"
            visible: layer.step === "rename"
            enabled: layer.validName
            glyph: "check"; text: "Salvar nome"
            onClicked: layer.run("rename")
        }
        MenuAction {
            objectName: "desktopFileTrashConfirm"
            visible: layer.step === "trash"
            glyph: "trash"; text: "Mover para a lixeira"; danger: true
            onClicked: layer.run("trash")
        }
        MenuAction {
            id: cancel
            objectName: "desktopFileCancel"
            visible: !!layer.step
            glyph: "close"; text: "Cancelar"
            onClicked: layer.dismiss()
        }
    }
}
