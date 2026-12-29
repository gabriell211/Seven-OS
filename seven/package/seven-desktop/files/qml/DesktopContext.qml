import QtQuick

Item {
    id: context
    required property var host
    readonly property bool active: host.panel === "context"
    readonly property bool shortcutsAllowed: active || (!host.panel && host.desktopFocused)
    property bool more: false
    property bool canPaste: false
    property bool canUndo: false
    property string section: ""
    property real triggerY: 0

    function openAt(x, y, expanded = false) {
        section = ""
        more = expanded
        canPaste = SevenSystem.desktopAction("canPaste")
        canUndo = SevenSystem.desktopAction("canUndo")
        main.origin = Qt.point(x, y)
        host.panel = "context"
    }
    function perform(action) {
        host.panel = ""
        SevenSystem.desktopAction(action)
    }
    function create(kind, target = "") {
        host.panel = ""
        SevenSystem.createDesktopItem(kind, target)
    }
    function refresh() {
        host.panel = ""
        SevenSystem.refreshDesktop()
    }
    onActiveChanged: if (!active) section = ""

    Shortcut {
        sequence: "Shift+F10"; enabled: context.shortcutsAllowed && !context.host.iconFocused
        onActivated: {
            if (context.active) {
                context.section = ""
                context.more = true
            } else context.openAt(context.width / 2, context.height / 3, true)
        }
    }
    Shortcut { sequence: "F5"; enabled: context.shortcutsAllowed; onActivated: context.refresh() }
    Shortcut { sequence: "Ctrl+Shift+N"; enabled: context.shortcutsAllowed; onActivated: context.create("folder") }
    Shortcut {
        sequence: "Ctrl+V"; enabled: context.shortcutsAllowed
        onActivated: if (SevenSystem.desktopAction("canPaste")) context.perform("paste")
    }
    Shortcut {
        sequence: "Ctrl+Z"; enabled: context.shortcutsAllowed
        onActivated: if (SevenSystem.desktopAction("canUndo")) context.perform("undo")
    }

    component Divider: Rectangle {
        x: 8; width: parent.width - 16; height: 1
        color: context.host.edge
    }
    component Branch: MenuAction {
        id: button
        required property string page
        branch: true
        highlighted: context.section === page || (page === "new" && context.section === "shortcut")
        function show() {
            context.triggerY = mapToItem(context, 0, 0).y
            context.section = page
        }
        onClicked: show()
        Timer {
            running: button.hovered && !button.highlighted && button.enabled
            interval: 200
            onTriggered: button.show()
        }
    }
    component Command: MenuAction {
        onHoveredChanged: if (hovered) context.section = ""
    }

    DesktopMenu {
        id: main
        objectName: "desktopMenu"
        host: context.host
        opened: context.active
        title: context.more ? "Mais opções" : "Área de trabalho"
        artwork: host.icon("seven")
        Branch { objectName: "desktopView"; page: "view"; glyph: "grid"; text: "Exibir"; visible: !context.more }
        Branch { objectName: "desktopSort"; page: "sort"; glyph: "list"; text: "Classificar por"; visible: !context.more }
        Command {
            objectName: "desktopRefresh"
            glyph: "reload"; text: "Atualizar"; shortcutText: "F5"
            visible: !context.more
            onClicked: context.refresh()
        }
        Divider { visible: !context.more }
        Branch { objectName: "desktopNew"; page: "new"; glyph: "plus"; text: "Novo"; visible: !context.more }
        Command {
            objectName: "desktopPaste"
            visible: context.canPaste
            glyph: "file"; text: "Colar"; shortcutText: "Ctrl+V"
            onClicked: context.perform("paste")
        }
        Command {
            objectName: "desktopUndo"
            visible: context.canUndo
            glyph: "restore"; text: "Desfazer criação"; shortcutText: "Ctrl+Z"
            onClicked: context.perform("undo")
        }
        Divider { visible: !context.more || context.canPaste || context.canUndo }
        Command {
            objectName: "desktopDisplay"
            glyph: "display"; text: "Configurações de exibição"
            visible: !context.more
            onClicked: context.perform("display")
        }
        Command {
            objectName: "desktopPersonalize"
            glyph: "palette"; text: "Personalizar"
            visible: !context.more
            onClicked: context.perform("personalize")
        }
        Command {
            objectName: "changeWallpaper"
            glyph: "image"; text: "Trocar papel de parede"
            visible: context.more
            onClicked: context.host.changeWallpaper()
        }
        Command {
            objectName: "toggleClock"
            glyph: "clock"; text: "Mostrar relógio"
            visible: context.more
            checkable: true; checked: SevenSystem.showClock
            onClicked: SevenSystem.showClock = checked
        }
        Command {
            objectName: "toggleShortcuts"
            glyph: "apps"; text: "Mostrar ícones"
            visible: context.more
            checkable: true; checked: SevenSystem.showShortcuts
            onClicked: SevenSystem.showShortcuts = checked
        }
        Divider {}
        Command {
            glyph: "folder"; text: "Pasta da área de trabalho"
            visible: context.more
            onClicked: context.perform("files")
        }
        Command {
            glyph: "system"; text: "Configurações"
            visible: context.more
            onClicked: context.host.launch("seven-settings")
        }
        Command {
            objectName: "desktopTerminal"
            artwork: context.host.icon("seven-terminal")
            text: "Abrir no Terminal"
            visible: !context.more
            onClicked: context.perform("terminal")
        }
        Divider {}
        Command {
            objectName: "desktopMore"
            glyph: context.more ? "back" : "more"
            text: context.more ? "Voltar" : "Mostrar mais opções"
            shortcutText: context.more || context.host.compact ? "" : "Shift+F10"
            onClicked: {
                context.section = ""
                context.more = !context.more
            }
        }
    }
    DesktopMenu {
        id: sub
        objectName: "desktopSubmenu"
        host: context.host
        opened: context.active && context.section !== ""
        title: context.section === "view" ? "Exibir" : context.section === "sort" ? "Classificar por"
             : context.section === "shortcut" ? "Criar atalho" : "Novo"
        artwork: host.glyph(context.section === "view" ? "grid" : context.section === "sort" ? "list" : "plus")
        width: host.compact ? 246 : 280
        x: main.x + main.width + width + 6 <= host.width - host.gap
           ? main.x + main.width + 6 : Math.max(host.gap, main.x - width - 6)
        y: Math.max(host.gap, Math.min(context.triggerY - 10, host.floorY - height))

        Repeater {
            model: [{size: 64, title: "Ícones grandes"}, {size: 48, title: "Ícones médios"}, {size: 32, title: "Ícones pequenos"}]
            delegate: MenuAction {
                required property var modelData
                objectName: "desktopSize" + modelData.size
                visible: context.section === "view"
                glyph: "apps"; text: modelData.title
                chosen: SevenSystem.desktopIconSize === modelData.size
                onClicked: SevenSystem.desktopIconSize = modelData.size
            }
        }
        Divider { visible: context.section === "view" }
        MenuAction {
            objectName: "desktopArrange"
            visible: context.section === "view"
            glyph: context.host.compact ? "" : "list"; text: "Organização automática"
            checkable: true; checked: SevenSystem.desktopAutoArrange
            onClicked: SevenSystem.desktopAutoArrange = checked
        }
        MenuAction {
            objectName: "desktopGrid"
            visible: context.section === "view"
            glyph: context.host.compact ? "" : "grid"; text: "Alinhar à grade"
            checkable: true; checked: SevenSystem.desktopSnapToGrid
            onClicked: SevenSystem.desktopSnapToGrid = checked
        }
        MenuAction {
            objectName: "desktopIconsVisible"
            visible: context.section === "view"
            glyph: context.host.compact ? "" : "display"; text: "Mostrar ícones"
            checkable: true; checked: SevenSystem.showShortcuts
            onClicked: SevenSystem.showShortcuts = checked
        }
        Repeater {
            model: [{key:"name", title:"Nome", icon:"edit"}, {key:"size", title:"Tamanho", icon:"drive"},
                    {key:"type", title:"Tipo de item", icon:"file"}, {key:"modified", title:"Data de modificação", icon:"clock"}]
            delegate: MenuAction {
                required property var modelData
                objectName: "desktopSort-" + modelData.key
                visible: context.section === "sort"
                glyph: modelData.icon; text: modelData.title
                chosen: SevenSystem.desktopSort === modelData.key
                onClicked: { SevenSystem.desktopSort = modelData.key; context.host.panel = "" }
            }
        }
        MenuAction {
            objectName: "desktopNewFolder"
            visible: context.section === "new"
            glyph: "folder"; text: "Pasta"; shortcutText: "Ctrl+Shift+N"
            onClicked: context.create("folder")
        }
        MenuAction {
            objectName: "desktopNewShortcut"
            visible: context.section === "new"
            glyph: "forward"; text: "Atalho"; branch: true
            onClicked: context.section = "shortcut"
        }
        MenuAction {
            objectName: "desktopNewText"
            visible: context.section === "new"
            glyph: "file"; text: "Documento de Texto"
            onClicked: context.create("text")
        }
        MenuAction {
            visible: context.section === "shortcut"
            glyph: "back"; text: "Voltar"
            onClicked: context.section = "new"
        }
        Repeater {
            id: availableApps
            model: Object.keys(context.host.catalog).filter(key => SevenSystem.isInstalled(key))
                   .sort((a, b) => context.host.label(a).localeCompare(context.host.label(b)))
            delegate: MenuAction {
                required property string modelData
                objectName: "desktopShortcut-" + modelData
                visible: context.section === "shortcut"
                artwork: context.host.icon(modelData)
                text: context.host.label(modelData)
                onClicked: context.create("shortcut", modelData)
            }
        }
        MenuAction {
            visible: context.section === "shortcut" && availableApps.count === 0
            enabled: false
            glyph: "info"; text: "Sem apps disponíveis"
        }
    }
}
