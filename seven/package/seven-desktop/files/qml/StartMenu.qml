import QtQuick
import QtQuick.Controls

GlassPanel {
    id: start
    required property var host
    property bool all: false
    property int selection: -1
    readonly property bool small: host.floorY < 550
    readonly property int inset: small ? 19 : 26
    readonly property string query: normalized(search.text)
    readonly property bool webSearch: !!query && !/^[a-z][\w+.-]*:/i.test(query) && !/^[^\s/]+\.[^\s]+$/.test(query)
    readonly property bool browsing: all || !!query
    property var androidApps: ({})
    readonly property var androidKeys: Object.keys(androidApps).sort((a, b) =>
        androidApps[a].localeCompare(androidApps[b]))
    readonly property var results: Object.keys(host.catalog).filter(key =>
        normalized(key + " " + host.catalog[key].join(" ")).includes(query)).concat(
            SevenSystem.liveSession && query && "instalar seven os instalador".includes(query) ? ["seven-setup"] : [],
            androidKeys.filter(key => normalized(key + " " + androidApps[key]).includes(query)))
    readonly property var shown: browsing ? results : SevenSystem.pinnedApps
    readonly property int columns: browsing ? 2 : Math.max(6, shown.length)
    readonly property int rows: Math.max(3, Math.min(4, Math.ceil(shown.length / columns)))
    width: Math.min(host.width - 2 * host.gap, 694)
    height: Math.min(host.floorY - 6, small ? 410 : 470)
    enabled: host.panel === "start"

    function normalized(text) {
        return text.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    }
    function begin() {
        androidApps = SevenSystem.androidApps()
        all = SevenSystem.pinnedApps.length === 0
        search.clear()
        selection = -1
        Qt.callLater(() => { if (start.enabled) search.forceActiveFocus() })
    }
    function move(step) {
        if (!shown.length) return
        selection = selection < 0 ? 0 : (selection + shown.length + step) % shown.length
        apps.positionViewAtIndex(selection, GridView.Contain)
    }
    function submit() {
        if (shown.length) {
            host.launch(shown[Math.max(0, selection)])
            return
        }
        let url = search.text.trim()
        if (!url) return
        if (webSearch) url = "https://duckduckgo.com/?q=" + encodeURIComponent(url)
        else if (!/^[a-z][\w+.-]*:/i.test(url)) url = "https://" + url
        if (SevenSystem.openBrowser(url, false)) host.panel = ""
    }
    onShownChanged: selection = -1
    TextField {
        id: search
        objectName: "startSearch"
        x: start.inset; y: start.inset
        width: parent.width - 2 * x; height: start.small ? 45 : 51
        leftPadding: 48; rightPadding: 46
        placeholderText: "Pesquisar aplicativos, jogos ou sites"
        Accessible.name: placeholderText
        color: start.host.ink
        font.pixelSize: 16
        placeholderTextColor: start.host.muted
        selectByMouse: true
        maximumLength: 4096
        selectionColor: start.host.accent
        selectedTextColor: "#102334"
        background: Rectangle {
            radius: 15
            color: start.host.light ? "white" : "#92091021"
            border.color: search.activeFocus ? Qt.alpha(start.host.accent, 0.62) : start.host.edge
            Image {
                x: 17; anchors.verticalCenter: parent.verticalCenter
                source: start.host.glyph("search")
                width: 20; height: width; sourceSize: Qt.size(48,48)
            }
        }
        Keys.onDownPressed: start.move(start.columns)
        Keys.onUpPressed: start.move(-start.columns)
        Keys.onRightPressed: event => {
            if (cursorPosition === length && !selectedText) start.move(1)
            else event.accepted = false
        }
        Keys.onLeftPressed: event => {
            if (start.selection >= 0) start.move(-1)
            else event.accepted = false
        }
        Keys.onEscapePressed: start.host.panel = ""
        onAccepted: start.submit()
    }
    SidebarButton {
        visible: !!search.text
        x: search.x + search.width - 41
        anchors.verticalCenter: search.verticalCenter
        hint: "Limpar busca"; glyph: "close"
        onClicked: { search.clear(); search.forceActiveFocus() }
    }
    Text {
        anchors.verticalCenter: switcher.verticalCenter
        x: start.inset + 6
        text: start.query ? "Resultados" : start.all ? "Todos os aplicativos" : "Fixados"
        font.pixelSize: 17
        font.weight: Font.DemiBold
        color: start.host.ink
    }
    SidebarButton {
        id: switcher
        y: search.y + search.height + (start.small ? 12 : 18)
        anchors.right: search.right
        glyph: start.browsing ? "back" : "grid"
        text: start.browsing ? "Voltar" : "Todos os apps"
        iconSize: 15
        height: 32
        background: Rectangle { radius: 10; color: switcher.hovered || switcher.visualFocus ? start.host.edge : start.host.card }
        onClicked: {
            start.all = !start.browsing
            search.clear()
            search.forceActiveFocus()
        }
    }
    GridView {
        id: apps
        objectName: "startApps"
        x: start.inset - 5
        y: switcher.y + switcher.height + 9
        width: parent.width - x * 2
        height: start.browsing ? footer.y - y - 13 : start.small ? 82 : 93
        readonly property bool scrollable: start.browsing && count > start.rows * start.columns
        cellWidth: Math.floor((width - (scrollable ? 10 : 0)) / start.columns)
        cellHeight: start.browsing ? Math.floor(height / start.rows) : height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: scrollable
        model: start.shown
        onModelChanged: positionViewAtBeginning()
        ScrollBar.vertical: ScrollBar {
            policy: apps.scrollable ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }
        delegate: AbstractButton {
            id: tile
            required property string modelData
            objectName: "start-" + modelData
            required property int index
            readonly property bool android: modelData.startsWith("android:")
            readonly property bool pinnable: !android && modelData !== "seven-setup" && modelData !== "seven-guard"
            readonly property bool pinned: pinnable && SevenSystem.pinnedApps.includes(modelData)
            width: apps.cellWidth
            height: apps.cellHeight
            hoverEnabled: true
            text: android ? start.androidApps[modelData] || "" : start.host.label(modelData)
            Accessible.name: android ? text + ", Android" : text
            onClicked: start.host.launch(modelData)
            onPressAndHold: if (pinnable) start.host.togglePin(modelData)
            TapHandler {
                enabled: tile.pinnable
                acceptedButtons: Qt.RightButton
                onTapped: {
                    const at = tile.mapToItem(start.host, tile.width, 0)
                    start.host.appMenu(tile.modelData, null, at.x, at.y)
                }
            }
            background: Rectangle {
                radius: 15
                color: tile.hovered || tile.visualFocus || start.selection === tile.index
                        ? Qt.alpha(start.host.ink, 0.09) : "transparent"
                border.color: tile.visualFocus || start.selection === tile.index ? start.host.accent : "transparent"
            }
            contentItem: Item {
                Image {
                    id: art
                    x: start.browsing ? 15 : (parent.width - width) / 2
                    y: start.browsing ? (parent.height - height) / 2 : 7
                    width: start.browsing ? Math.min(42, tile.height - 6) : start.small ? 44 : 50
                    height: width
                    source: start.host.icon(tile.modelData)
                    sourceSize: Qt.size(124,124)
                    scale: tile.down ? 0.92 : tile.hovered ? 1.06 : 1
                    Behavior on scale { NumberAnimation { duration: 100 } }
                }
                Column {
                    x: start.browsing ? 70 : 1
                    y: start.browsing ? (parent.height - height) / 2 : art.y + art.height + 5
                    width: parent.width - x - (tile.android ? 12 : start.browsing ? 56 : 1)
                    Text {
                        width: parent.width
                        text: tile.text
                        textFormat: Text.PlainText
                        color: start.host.ink
                        font.pixelSize: start.browsing ? 15 : start.columns > 6 ? 12 : 13
                        font.weight: Font.Medium
                        horizontalAlignment: start.browsing ? Text.AlignLeft : Text.AlignHCenter
                        elide: Text.ElideRight
                    }
                    Text {
                        visible: tile.android
                        text: "Android"
                        color: start.host.muted
                        font.pixelSize: 12
                    }
                }
                SidebarButton {
                    visible: start.browsing && tile.pinnable
                    anchors.right: parent.right; anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    hint: tile.pinned ? "Desafixar" : "Fixar"
                    glyph: "pin"
                    selected: tile.pinned
                    onClicked: start.host.togglePin(tile.modelData)
                }
            }
        }
    }
    AbstractButton {
        x: start.inset
        y: apps.y
        width: search.width; height: 68
        visible: !start.shown.length
        hoverEnabled: true
        text: start.webSearch ? "Pesquisar no DuckDuckGo" : start.query ? "Abrir no Seven Browser" : "Escolha aplicativos para fixar"
        onClicked: {
            if (start.query) start.submit()
            else start.all = true
        }
        background: Rectangle { color: parent.hovered ? start.host.edge : start.host.card; radius: 14 }
        contentItem: Row {
            leftPadding: 16; spacing: 14
            Image {
                anchors.verticalCenter: parent.verticalCenter
                source: start.query ? start.host.icon("seven-browser") : start.host.glyph("pin")
                width: 38; height: width; sourceSize: Qt.size(76,76)
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                color: start.host.ink
                text: parent.parent.text
                font.pixelSize: 15
            }
        }
    }
    Column {
        id: activity
        x: start.inset
        y: footer.y - height - (start.small ? 14 : 23)
        visible: !start.browsing
        spacing: start.small ? 9 : 13
        readonly property bool recent: SevenSystem.recentApps.length > 0
        Text {
            x: 6
            text: activity.recent ? "Recentes" : "Acesso rápido"
            font.pixelSize: 17
            font.weight: Font.DemiBold
            color: start.host.ink
        }
        Row {
            spacing: 12
            Repeater {
                objectName: "startActions"
                model: activity.recent ? (SevenSystem.recentApps.length > 1 ? SevenSystem.recentApps.slice(0,2)
                                           : [SevenSystem.recentApps[0], "private"]) : ["private", "background"]
                delegate: AbstractButton {
                    id: action
                    required property string modelData
                    readonly property bool privateMode: modelData === "private"
                    readonly property bool wallpaper: modelData === "background"
                    width: (search.width - 12) / 2
                    height: start.small ? 64 : 76
                    hoverEnabled: true
                    text: privateMode ? "Janela privada" : wallpaper ? "Papel de parede" : start.host.label(modelData)
                    background: Rectangle {
                        color: action.hovered || action.visualFocus ? start.host.edge
                               : action.privateMode ? Qt.alpha(start.host.accent, 0.11) : start.host.card
                        radius: 15
                        border.color: action.visualFocus ? start.host.accent : start.host.edge
                    }
                    contentItem: Item {
                        Image {
                            x: 16; width: 42; height: width
                            anchors.verticalCenter: parent.verticalCenter
                            source: action.wallpaper ? "qrc:/seven/wallpapers/" + (SevenSystem.wallpaper === "laguna" ? "horizonte.jpg"
                                    : SevenSystem.wallpaper === "horizonte" ? "aurora.svg"
                                    : SevenSystem.wallpaper === "aurora" ? "aura.jpg" : "laguna.jpg")
                                    : start.host.icon(action.privateMode ? "seven-browser" : action.modelData)
                            fillMode: Image.PreserveAspectCrop
                            clip: true
                            sourceSize: Qt.size(92,92)
                        }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 71; spacing: 2
                            Text { text: action.text; font.pixelSize: 15; font.weight: Font.DemiBold; color: start.host.ink }
                            Text {
                                text: action.privateMode ? "Seven Browser" : action.wallpaper ? "Trocar paisagem" : "Abrir novamente"
                                font.pixelSize: 13
                                color: start.host.muted
                            }
                        }
                        Image {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.right: parent.right; anchors.rightMargin: 15
                            width: 16; height: width; sourceSize: Qt.size(32,32)
                            source: start.host.glyph("chevron")
                        }
                    }
                    onClicked: {
                        if (privateMode) {
                            if (SevenSystem.openPrivateBrowser()) start.host.panel = ""
                        } else if (wallpaper) {
                            start.host.changeWallpaper()
                            start.host.panel = ""
                        } else start.host.launch(modelData)
                    }
                }
            }
        }
    }
    Item {
        id: footer
        anchors.bottom: parent.bottom
        width: parent.width; height: start.small ? 64 : 76
        Rectangle { width: parent.width; height: 1; color: start.host.edge }
        Rectangle {
            x: start.inset + 3
            anchors.verticalCenter: parent.verticalCenter
            width: 38; height: width; radius: width / 2
            gradient: Gradient {
                GradientStop { position: 0; color: start.host.accent }
                GradientStop { position: 1; color: "#799efe" }
            }
            Text { anchors.centerIn: parent; color: "#102338"; text: SevenSystem.desktopUser.charAt(0).toUpperCase(); font.pixelSize: 18; font.bold: true }
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            x: start.inset + 54
            width: Math.max(0, (installer.visible ? installer.x : footerActions.x) - x - 12)
            text: SevenSystem.desktopUser
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font.pixelSize: 15; font.weight: Font.DemiBold
            color: start.host.ink
        }
        AbstractButton {
            id: installer
            objectName: "startInstaller"
            visible: SevenSystem.liveSession
            anchors.right: footerActions.left
            anchors.rightMargin: start.inset
            anchors.verticalCenter: parent.verticalCenter
            width: 197; height: start.small ? 42 : 46
            text: "Instalar Seven OS"
            Accessible.name: text
            hoverEnabled: true
            onClicked: start.host.launch("seven-setup")
            background: Rectangle {
                color: installer.down ? Qt.darker(start.host.accent, 1.1)
                     : installer.hovered ? Qt.lighter(start.host.accent, 1.12) : start.host.accent
                radius: 13
                border.width: installer.visualFocus ? 2 : 0
                border.color: start.host.ink
            }
            contentItem: Item {
                Row {
                    anchors.centerIn: parent
                    spacing: 9
                    Image {
                        width: 32; height: width; sourceSize: Qt.size(64,64)
                        source: start.host.icon("seven-setup")
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: installer.text
                        font.pixelSize: 15; font.weight: Font.DemiBold
                        color: "#102334"
                    }
                }
            }
        }
        Row {
            id: footerActions
            anchors.right: parent.right; anchors.rightMargin: start.inset
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            SidebarButton { objectName: "startTheme"; glyph: start.host.light ? "moon" : "sun"; hint: "Alternar tema"; onClicked: SevenSystem.lightTheme = !start.host.light }
            SidebarButton { glyph: "system"; hint: "Configurações"; onClicked: start.host.launch("seven-settings") }
            SidebarButton { glyph: "power"; hint: "Energia"; onClicked: { start.host.powerAction = ""; start.host.panel = "power" } }
        }
    }
}
