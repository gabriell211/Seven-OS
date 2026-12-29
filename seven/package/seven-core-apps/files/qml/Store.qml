import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs

Window {
    id: root
    width: 1040; height: 685
    minimumWidth: 590; minimumHeight: 380
    visible: true
    title: "Seven Store"
    color: light ? "#f2f5fa" : "#0f172b"

    readonly property bool light: SevenSystem.lightTheme
    readonly property color accent: SevenSystem.accent
    readonly property color ink: light ? "#16243c" : "#f4f7ff"
    readonly property color muted: light ? "#50617a" : "#b5c5de"
    readonly property color line: light ? "#dce4ef" : "#2a3a59"
    readonly property color surface: light ? "#ffffff" : "#192640"
    readonly property color highlight: light ? "#075d67" : accent
    readonly property color warning: light ? "#8a4512" : "#ffcb89"
    readonly property bool compact: width < 850 || height < 540
    readonly property int gap: compact ? 12 : 20
    readonly property bool preparingSteam: Steam.state === "prepare"
    readonly property bool busy: Catalog.operation !== "" || preparingSteam
    property bool steamFeedback: false
    readonly property var steamApp: ({
        id: "steam", title: "Steam", category: "Jogos",
        description: "Cliente oficial da Valve para jogar e acessar sua biblioteca.",
        steam: true
    })
    // Steam has its own installer and must never be dispatched to the package catalog.
    readonly property var storeApps: Catalog.available
        ? [steamApp].concat(Catalog.apps.filter(app => app.id !== "steam")) : []
    readonly property bool installing: Catalog.operation === "install" || Catalog.operation === "update"
    readonly property int updates: Catalog.apps.filter(app => app.updateAvailable).length
    readonly property bool dialogOpen: confirm.visible || installer.visible || download.visible
    readonly property var categories: [
        ["Produtividade", "edit"], ["Multimídia", "play"], ["Criação", "palette"],
        ["Internet", "globe"], ["Utilitários", "grid"], ["Jogos", "star"]
    ]
    readonly property var nativeApps: [
        { title: "Seven Browser", description: "Navegue na web e organize seus favoritos.", command: "seven-browser" },
        { title: "Seven Mail", description: "Leia e escreva e-mails ou abra arquivos .eml.", command: "seven-mail" },
        { title: "Seven Guard", description: "Confira o antivírus, a quarentena e o firewall.", command: "seven-guard" },
        { title: "Jogos", description: "Prepare a Steam e acesse sua biblioteca de jogos.", command: "seven-games" },
        { title: "Seven Android", description: "Abra APKs em janelas do Seven OS.", command: "seven-android" },
        { title: "Arquivos", description: "Encontre pastas e abra arquivos e programas.", command: "seven-files" },
        { title: "Configurações", description: "Personalize o sistema, o som e a rede Wi-Fi.", command: "seven-settings" },
        { title: "Terminal", description: "Execute comandos e scripts.", command: "seven-terminal" },
        { title: "Monitor do Sistema", description: "Acompanhe o uso de CPU, memória e disco.", command: "seven-monitor" }
    ]
    property string page: Catalog.available ? "Descobrir" : "Seven OS"
    property int featuredIndex: 0
    property string notice: ""
    property bool failed: false
    readonly property string query: normalize(search.text)
    readonly property var items: {
        const store = storeApps
        let list
        if (page === "Descobrir") list = query ? store.concat(nativeApps) : store
        else if (page === "Seven OS") list = nativeApps
        else if (page === "Instalados") list = store.concat(nativeApps).filter(app => installed(app))
        else list = store.filter(app => app.category === page)
        return !query ? list : list.filter(app => normalize([app.title, app.description, app.id || "",
                                                               app.category || "Seven OS"].join(" ")).includes(query))
    }
    readonly property var highlights: ["steam", "vlc", "inkscape", "libreoffice-writer"].map(
        id => storeApps.find(app => app.id === id)).filter(app => !!app)
    readonly property var featured: highlights[featuredIndex] || null
    readonly property bool showFeature: page === "Descobrir" && !query && !!featured && width >= 720 && height >= 510

    function normalize(value) {
        return value.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    }
    function glyph(name, white) {
        return "qrc:/seven/icons/" + name + (light && !white ? "-dark" : "") + ".svg"
    }
    function icon(app) {
        return app.command ? "qrc:/seven/icons/" + app.command + ".svg" : "qrc:/seven/store/" + app.id + ".svg"
    }
    function installed(app) {
        if (app.steam) return Steam.state === "ready" || Steam.state === "launch"
        if (app.command === "seven-guard") return Catalog.guardAvailable
        return app.command ? SevenSystem.isInstalled(app.command) : app.installed
    }
    function actionable(app) {
        if (app.steam) return Steam.state === "ready" || (!busy && !["idle", "status", "launch"].includes(Steam.state))
        if (app.command) return installed(app)
        if (app.installed) return !Catalog.launching && app.id !== Catalog.currentId
        return !busy
    }
    function actionText(app) {
        if (app.steam) {
            if (Catalog.live) return "Requisitos"
            if (preparingSteam) return "Instalando…"
            if (Steam.state === "ready") return "Abrir"
            if (Steam.state === "install") return "Instalar"
            if (Steam.state === "launch") return "Em uso"
            if (Steam.state === "error") return "Verificar"
            return "Verificando…"
        }
        if (app.command) return installed(app) ? "Abrir" : "Ausente"
        if (app.id === Catalog.launching) return "Abrindo…"
        if (app.id === Catalog.currentId) return Catalog.operation === "update" ? "Atualizando…" : "Instalando…"
        if (app.updateAvailable) return "Atualizar"
        return app.installed ? "Abrir" : "Instalar"
    }
    function notify(message, error) {
        dismiss.stop()
        failed = !!error
        notice = message
        if (message && !error) dismiss.restart()
    }
    function choose(app) {
        if (!app || !actionable(app)) return
        if (app.steam && Catalog.live) {
            notify("A Steam exige o Seven OS instalado em disco. A sessão Live não oferece suporte ao cliente da Valve.", true)
        } else if (app.steam && Steam.state === "error") {
            steamFeedback = true
            Steam.refresh()
        } else if (app.steam && installed(app)) {
            steamFeedback = true
            notify("Abrindo a Steam… Para encerrar, saia pelo cliente da Valve.")
            Steam.launch()
        } else if (app.command) {
            if (SevenSystem.launch(app.command)) notify("Abrindo " + app.title + "…")
        } else if (app.installed && !app.updateAvailable) {
            Catalog.launch(app.id)
        } else {
            download.app = app
            download.open()
        }
    }
    function selectPage(name) {
        search.clear()
        page = name
        grid.currentIndex = items.length ? 0 : -1
        grid.positionViewAtBeginning()
    }
    function selectInstaller() {
        if (SevenSystem.wineInstalled) installer.open()
        else notify("O Wine ou o instalador local não está disponível nesta imagem.", true)
    }
    function focusSearch() {
        search.forceActiveFocus()
        search.selectAll()
    }

    function refreshStore() {
        notify("")
        Catalog.refresh()
        if (Steam.state !== "launch") Steam.refresh()
    }

    Component.onCompleted: if (Catalog.available) {
        Catalog.load()
        Steam.refresh()
    }
    onClosing: close => {
        if (installing || preparingSteam || Steam.state === "launch") {
            close.accepted = false
            showMinimized()
        }
    }
    Shortcut { sequence: "Ctrl+F"; enabled: !root.dialogOpen; onActivated: root.focusSearch() }
    Shortcut { sequence: "Ctrl+O"; enabled: !root.dialogOpen; onActivated: root.selectInstaller() }
    Shortcut { sequence: "F5"; enabled: Catalog.available && !root.busy && !root.dialogOpen; onActivated: root.refreshStore() }
    Timer { id: dismiss; interval: 4800; onTriggered: root.notice = "" }
    Connections {
        target: SevenSystem
        function onOperationFailed(message) { root.notify(message, true) }
    }
    Connections {
        target: Steam
        function onChanged() {
            if (root.steamFeedback && ["ready", "install", "error"].includes(Steam.state)) {
                root.steamFeedback = false
                root.notify(Steam.message, Steam.state === "error")
            }
        }
    }
    Connections {
        target: Catalog
        function onAppsChanged() {
            if (root.featuredIndex >= root.highlights.length) root.featuredIndex = 0
            if (download.visible && download.updating) {
                const item = Catalog.apps.find(app => app.id === download.app.id)
                if (!item || !item.updateAvailable) download.reject()
            }
        }
        function onResult(operation, success, message) {
            if (!success) root.notify(message, true)
            else if (operation === "install") root.notify(message || "Aplicativo instalado.")
            else if (operation === "launch") root.notify(message || "Abrindo aplicativo…")
            else if (operation === "update") root.notify(message || "Aplicativo atualizado.")
            else if (operation === "refresh") root.notify(message || "Verificação de atualizações concluída.")
        }
    }

    component Caption: Text {
        color: root.ink
        font.pixelSize: 14
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component ActionButton: AbstractButton {
        id: action
        property bool primary: false
        property bool white: false
        implicitWidth: label.implicitWidth + 30
        implicitHeight: 35
        hoverEnabled: true
        opacity: enabled ? 1 : 0.64
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            radius: 10
            color: action.white ? "#f2faff" : action.primary ? root.accent
                 : Qt.alpha(root.accent, action.hovered ? .23 : .13)
            border.color: action.visualFocus ? (action.white ? root.accent : root.ink) : "transparent"
            border.width: 2
            opacity: action.down ? .78 : action.hovered ? .9 : 1
        }
        contentItem: Caption {
            id: label
            text: action.text
            font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter
            color: action.primary || action.white ? "#0e2239" : root.ink
        }
    }

    component IconButton: AbstractButton {
        id: action
        required property string symbol
        property bool white: false
        implicitWidth: 34; implicitHeight: 34
        hoverEnabled: true
        Accessible.name: text
        ToolTip.visible: hovered
        ToolTip.text: text
        ToolTip.delay: 600
        padding: 8
        Keys.onReturnPressed: clicked()
        opacity: enabled ? 1 : .45
        background: Rectangle {
            color: action.hovered || action.visualFocus ? "#30a2bddf"
                 : action.white ? "#1affffff" : "transparent"
            radius: 10
            border.color: action.visualFocus ? root.accent : "transparent"
        }
        contentItem: Image {
            source: root.glyph(action.symbol, action.white)
            sourceSize: Qt.size(40, 40)
            fillMode: Image.PreserveAspectFit
        }
    }

    component Nav: AbstractButton {
        id: nav
        required property string symbol
        readonly property bool active: text === root.page
        width: rail.width - 20
        height: sections.rowHeight
        hoverEnabled: true
        Accessible.name: text
        Accessible.selected: active
        onClicked: root.selectPage(text)
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            color: nav.active ? Qt.alpha(root.accent, root.light ? .21 : .15)
                : nav.hovered || nav.visualFocus ? Qt.alpha(root.ink,.06) : "transparent"
            radius: 10
            border.color: nav.visualFocus ? root.accent : "transparent"
        }
        contentItem: Item {
            Image {
                x: 12; width: 18; height: width
                anchors.verticalCenter: parent.verticalCenter
                source: root.glyph(nav.symbol, false)
                sourceSize: Qt.size(40, 40)
            }
            Caption {
                x: 40
                anchors.verticalCenter: parent.verticalCenter
                text: nav.text
                color: nav.active ? root.highlight : root.ink
                font.weight: nav.active ? Font.DemiBold : Font.Normal
                font.pixelSize: root.compact ? 13 : 14
            }
        }
    }

    Rectangle {
        id: rail
        width: root.compact ? 161 : 190
        height: parent.height
        color: root.light ? "#ffffff" : "#111d34"
        Rectangle { width: 1; height: parent.height; anchors.right: parent.right; color: root.line }
        Row {
            id: brand
            x: 15; y: root.compact ? 13 : 19
            spacing: 9
            Image {
                width: root.compact ? 30 : 34; height: width
                source: "qrc:/seven/icons/seven-store.svg"
                sourceSize: Qt.size(80, 80)
            }
            Caption {
                anchors.verticalCenter: parent.verticalCenter
                text: root.title
                font.bold: true
                font.pixelSize: root.compact ? 17 : 19
            }
        }
        Flickable {
            id: navigation
            anchors.top: brand.bottom; anchors.topMargin: root.gap
            anchors.bottom: windowsButton.top; anchors.bottomMargin: 10
            width: parent.width
            clip: true
            contentWidth: width; contentHeight: sections.height
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            Column {
                id: sections
                x: 10; spacing: root.height < 455 ? 1 : 3
                readonly property int rowHeight: Math.max(26, Math.min(root.compact ? 36 : 40,
                    Math.floor((navigation.height - (categoryLabel.visible ? categoryLabel.height : 0)
                                - spacing * (categoryLabel.visible ? 9 : 8)) / 9)))
                Nav { symbol: "home"; text: "Descobrir"; visible: Catalog.available }
                Nav { symbol: "check"; text: "Instalados"; visible: Catalog.available }
                Nav { symbol: "apps"; text: "Seven OS" }
                Caption {
                    id: categoryLabel
                    visible: Catalog.available && root.height >= 455
                    height: root.compact ? 38 : 48
                    leftPadding: 12; topPadding: 8
                    text: "CATEGORIAS"; color: root.muted
                    font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 1.2
                }
                Repeater {
                    model: Catalog.available ? root.categories : []
                    Nav {
                        required property var modelData
                        text: modelData[0]; symbol: modelData[1]
                    }
                }
            }
        }
        AbstractButton {
            id: windowsButton
            x: 10; width: parent.width - 20; height: 60
            anchors.bottom: parent.bottom; anchors.bottomMargin: 12
            text: "Apps Windows"
            Accessible.name: "Escolher instalador Windows .exe ou .msi com Wine"
            hoverEnabled: true
            ToolTip.visible: hovered; ToolTip.delay: 500
            ToolTip.text: "Instalar com Wine  ·  Ctrl+O"
            onClicked: root.selectInstaller()
            Keys.onReturnPressed: clicked()
            background: Rectangle {
                radius: 12
                color: Qt.alpha("#4295ff", windowsButton.hovered ? .22 : .12)
                border.color: windowsButton.visualFocus ? root.accent : Qt.alpha("#4c94e8",.26)
            }
            contentItem: Row {
                leftPadding: root.compact ? 9 : 12; spacing: 8
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 24; height: width
                    radius: 7
                    color: "#2964ba"
                    Image {
                        anchors.centerIn: parent
                        source: "qrc:/seven/icons/windows.svg"
                        width: 17; height: width
                        sourceSize: Qt.size(40, 40)
                    }
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2
                    Caption { text: windowsButton.text; font.pixelSize: 13; font.weight: Font.DemiBold }
                    Caption { text: "Instalar com Wine"; color: root.muted; font.pixelSize: 12 }
                }
            }
        }
    }

    component Spotlight: Rectangle {
        radius: 19
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#153160" }
            GradientStop { position: 1; color: ["#166fa2", "#0f727b", "#5842a1", "#1d64a3"][root.featuredIndex] || "#126183" }
        }
        border.color: "#35658c"
        Item {
            width: Math.min(342, parent.width * .42, parent.height * 1.88)
            height: width * 188 / 342
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            Image {
                anchors.fill: parent
                source: "qrc:/seven/store/spotlight.svg"
                sourceSize: Qt.size(684, 376)
            }
            Image {
                anchors.centerIn: parent
                anchors.horizontalCenterOffset: parent.width * .04
                width: parent.width * .32; height: width
                rotation: root.featured && root.featured.steam ? 0 : 10
                source: root.featured ? root.icon(root.featured) : ""
                sourceSize: Qt.size(232, 232)
            }
        }
        Column {
            x: root.compact ? 20 : 25
            width: parent.width * .6 - x
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            Caption {
                text: root.featured && root.featured.steam ? "EM DESTAQUE  ·  VALVE" : "EM DESTAQUE"
                font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1.5
                color: "#99f7ed"
            }
            Caption {
                width: parent.width
                text: root.featured ? root.featured.title : ""
                font.pixelSize: root.compact ? 24 : 28
                font.bold: true
                color: "#ffffff"
            }
            Caption {
                width: parent.width
                text: root.featured ? root.featured.description : ""
                wrapMode: Text.WordWrap; maximumLineCount: 2
                font.pixelSize: root.compact ? 13 : 14
                color: "#e0edff"
            }
            Row {
                topPadding: 10; spacing: 8
                ActionButton {
                    white: true
                    text: root.featured ? root.actionText(root.featured) : ""
                    Accessible.name: root.featured ? text + " " + root.featured.title : ""
                    enabled: !!root.featured && root.actionable(root.featured)
                    onClicked: root.choose(root.featured)
                }
                Item { width: 4; height: 1 }
                IconButton {
                    symbol: "back"; text: "Destaque anterior"; white: true
                    visible: root.highlights.length > 1
                    onClicked: root.featuredIndex = (root.featuredIndex + root.highlights.length - 1) % root.highlights.length
                }
                IconButton {
                    symbol: "forward"; text: "Próximo destaque"; white: true
                    visible: root.highlights.length > 1
                    onClicked: root.featuredIndex = (root.featuredIndex + 1) % root.highlights.length
                }
            }
        }
    }

    ColumnLayout {
        anchors.left: rail.right; anchors.right: parent.right
        anchors.top: parent.top; anchors.bottom: parent.bottom
        anchors.margins: root.gap; anchors.bottomMargin: 3
        spacing: root.compact ? 10 : 15

        RowLayout {
            Layout.fillWidth: true
            Layout.rightMargin: 10
            spacing: 10
            TextField {
                id: search
                Layout.fillWidth: true
                Layout.preferredWidth: 525
                Layout.maximumWidth: 525
                Layout.preferredHeight: 40
                leftPadding: 41; rightPadding: 38
                focus: true
                placeholderText: root.page === "Descobrir" ? "Pesquisar aplicativos" : "Pesquisar em " + root.page
                Accessible.name: placeholderText
                selectByMouse: true
                color: root.ink
                selectionColor: root.accent; selectedTextColor: "#0a1122"
                placeholderTextColor: root.muted
                font.pixelSize: 14
                background: Rectangle {
                    color: root.surface
                    border.color: search.activeFocus ? root.accent : root.line
                    radius: 12
                }
                Image {
                    x: 14; anchors.verticalCenter: parent.verticalCenter
                    source: root.glyph("search", false)
                    sourceSize: Qt.size(40, 40)
                    width: 18; height: 18
                }
                IconButton {
                    visible: search.text.length > 0
                    symbol: "close"; text: "Limpar pesquisa"
                    anchors.right: parent.right; anchors.rightMargin: 4
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: { search.clear(); root.focusSearch() }
                }
                onTextChanged: {
                    grid.currentIndex = root.items.length ? 0 : -1
                    grid.positionViewAtBeginning()
                }
                onAccepted: root.choose(root.items[0])
                Keys.onDownPressed: if (grid.count) grid.forceActiveFocus(Qt.TabFocusReason)
                Keys.onEscapePressed: clear()
            }
            Item { Layout.fillWidth: true }
            Caption {
                visible: Catalog.available && root.width > 715
                text: Catalog.live ? "Sessão Live" : root.updates === 1 ? "1 atualização"
                      : root.updates ? root.updates + " atualizações" : "Catálogo"
                color: Catalog.live ? root.warning : root.muted
                font.pixelSize: 13
            }
            IconButton {
                visible: Catalog.available
                text: "Verificar atualizações  ·  F5"; symbol: "reload"
                enabled: !root.busy
                onClicked: root.refreshStore()
            }
        }

        Rectangle {
            id: status
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(51, statusLabel.implicitHeight + 24)
            visible: root.busy || !!root.notice
            color: root.failed && !root.busy ? Qt.alpha("#fa9850",.13) : Qt.alpha(root.accent,.11)
            radius: 11
            Accessible.role: Accessible.AlertMessage
            Accessible.name: statusLabel.text
            Caption {
                id: statusLabel
                x: 14; width: parent.width - (root.busy ? 28 : 57)
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: 13
                color: root.failed && !root.busy ? root.warning : root.ink
                text: {
                    if (!root.busy) return root.notice
                    if (root.preparingSteam) return Steam.message
                    if (Catalog.operation === "list") return "Consultando o catálogo local…"
                    if (Catalog.operation === "refresh") return "Verificando atualizações… Você pode abrir os aplicativos instalados."
                    const app = Catalog.apps.find(item => item.id === Catalog.currentId)
                    const name = app ? app.title : "o aplicativo"
                    const verb = Catalog.operation === "update" ? "Atualizando " : "Instalando "
                    return verb + name + "… Você pode minimizar a loja."
                }
                maximumLineCount: root.compact ? 3 : 5
                wrapMode: Text.Wrap
            }
            ProgressBar {
                anchors.left: parent.left; anchors.right: parent.right
                anchors.leftMargin: 12; anchors.rightMargin: 12
                anchors.bottom: parent.bottom; anchors.bottomMargin: 4
                height: 4
                visible: root.busy
                indeterminate: root.busy
            }
            IconButton {
                visible: !root.busy
                text: "Fechar aviso"; symbol: "close"
                anchors.right: parent.right; anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.notify("")
            }
        }

        GridView {
            id: grid
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            readonly property int columns: width >= 1000 ? 3 : width >= 651 ? 2 : 1
            readonly property int heroHeight: !root.showFeature ? 0 : root.compact ? 165
                                                : Math.max(148, Math.min(181, root.height - 465))
            readonly property int headingHeight: !root.showFeature ? 44 : root.height < 635 ? 47 : 59
            readonly property int rowSpace: height - heroHeight - headingHeight + 7
            cellWidth: Math.floor(width / columns)
            cellHeight: Math.max(108, Math.min(124, Math.floor(rowSpace / Math.max(1, Math.floor(rowSpace / 108)))))
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationEnabled: true
            model: root.items
            ScrollBar.vertical: ScrollBar {}
            Keys.onReturnPressed: root.choose(root.items[currentIndex])
            Keys.onEnterPressed: root.choose(root.items[currentIndex])
            Keys.onEscapePressed: { search.clear(); root.focusSearch() }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Up && currentIndex < columns) {
                    root.focusSearch()
                    event.accepted = true
                }
            }
            header: Column {
                width: grid.width - 10
                // Wait for the actual header layout when the catalog arrives.
                onHeightChanged: if (root.showFeature) Qt.callLater(function() { grid.positionViewAtBeginning() })
                Spotlight {
                    visible: root.showFeature
                    width: parent.width
                    height: grid.heroHeight
                }
                RowLayout {
                    width: parent.width
                    height: grid.headingHeight
                    Caption {
                        Layout.fillWidth: true
                        text: root.query ? "Resultados da busca" : root.page === "Descobrir" ? "Todos os aplicativos" : root.page
                        font.pixelSize: root.compact ? 18 : 20; font.bold: true
                    }
                    Caption {
                        text: grid.count === 1 ? "1 aplicativo" : grid.count + " aplicativos"
                        color: root.muted
                        font.pixelSize: 13
                    }
                }
            }
            delegate: AbstractButton {
                id: tile
                required property var modelData
                required property int index
                readonly property bool selected: GridView.isCurrentItem && grid.activeFocus
                readonly property bool installed: root.installed(modelData)
                readonly property bool openOnly: installed && !modelData.updateAvailable
                width: grid.cellWidth - 10; height: grid.cellHeight - 10
                hoverEnabled: true
                enabled: root.actionable(modelData)
                focusPolicy: Qt.NoFocus
                text: root.actionText(modelData)
                Accessible.name: text + " " + modelData.title
                Accessible.description: modelData.description
                onClicked: {
                    grid.currentIndex = index
                    root.choose(modelData)
                }
                background: Rectangle {
                    radius: 15
                    color: tile.hovered ? Qt.tint(root.surface, Qt.alpha(root.accent,.065)) : root.surface
                    border.color: tile.selected || tile.hovered ? root.accent : root.line
                }
                contentItem: Item {
                    Image {
                        id: tileIcon
                        x: 14; y: 13
                        width: 43; height: width
                        sourceSize: Qt.size(98, 98)
                        source: root.icon(tile.modelData)
                        visible: tileIcon.status !== Image.Error
                    }
                    Image {
                        visible: tileIcon.status === Image.Error
                        anchors.fill: tileIcon
                        source: visible ? "qrc:/seven/icons/seven-store.svg" : ""
                        sourceSize: Qt.size(96, 96)
                    }
                    Caption {
                        x: 67; y: 13
                        width: badge.x - x - 6
                        text: tile.modelData.title
                        font.pixelSize: tile.width < 342 ? 14 : 16
                        font.bold: true
                    }
                    Caption {
                        x: 67; y: 36
                        width: badge.x - x - 4
                        text: tile.modelData.category || "Seven OS"
                        font.pixelSize: 12; color: root.muted
                    }
                    Rectangle {
                        id: badge
                        anchors.right: parent.right; anchors.rightMargin: 13
                        y: 18; height: 31; width: Math.max(67, actionLabel.implicitWidth + 24)
                        radius: 10
                        color: tile.openOnly ? Qt.alpha(root.accent,.13) : tile.enabled ? root.accent : root.line
                        Caption {
                            id: actionLabel
                            anchors.centerIn: parent
                            text: tile.text; font.pixelSize: 13; font.weight: Font.DemiBold
                            color: !tile.enabled ? root.muted : tile.openOnly ? root.highlight : "#102238"
                        }
                    }
                    Caption {
                        x: 16; y: 63; width: parent.width - 32
                        text: tile.modelData.description
                        font.pixelSize: 13; color: root.muted
                        maximumLineCount: 2
                        wrapMode: Text.WordWrap
                    }
                }
            }
            Column {
                visible: !grid.count && !root.busy
                anchors.centerIn: parent
                width: parent.width
                spacing: 8
                Caption {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "Nenhum aplicativo encontrado"
                    font.pixelSize: 17
                    font.bold: true
                }
                Caption {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: root.query ? "Tente outro termo ou limpe a pesquisa." : "Consulte outra categoria ou atualize o catálogo."
                    color: root.muted
                }
            }
        }
    }

    Dialog {
        id: download
        property var app: null
        readonly property bool steam: !!app && !!app.steam
        readonly property bool updating: !!app && !!app.updateAvailable
        modal: true; focus: true
        closePolicy: Popup.CloseOnEscape
        anchors.centerIn: parent
        width: Math.min(root.width - 36, 477)
        padding: root.compact ? 16 : 22
        background: Rectangle { color: root.surface; radius: 17; border.color: root.line }
        header: Item {}
        contentItem: ColumnLayout {
            spacing: 13
            RowLayout {
                spacing: 12
                Image {
                    source: download.app ? root.icon(download.app) : ""
                    sourceSize: Qt.size(108, 108)
                    Layout.preferredWidth: 47; Layout.preferredHeight: 47
                }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 2
                    Caption {
                        text: download.app ? (download.updating ? "Atualizar " : "Instalar ") + download.app.title + "?" : ""
                        font.pixelSize: 20; font.bold: true
                        Layout.fillWidth: true
                    }
                    Caption {
                        text: download.steam ? "Jogos  ·  Valve" : download.app ? download.app.category + "  ·  " + download.app.id : ""
                        color: root.muted; font.pixelSize: 13
                        Layout.fillWidth: true
                    }
                }
            }
            Caption {
                Layout.fillWidth: true; text: download.app ? download.app.description : ""
                wrapMode: Text.WordWrap; maximumLineCount: 3
            }
            Caption {
                Layout.fillWidth: true; color: root.muted
                text: download.updating
                    ? "A Seven Store vai baixar a atualização de um repositório assinado. Salve seu trabalho e feche o aplicativo antes de atualizar."
                    : download.steam
                    ? "A Seven Store vai baixar o instalador oficial da Valve e as bibliotecas de 32 e 64 bits. Reserve 8 GiB livres, além do espaço dos jogos. Na primeira abertura, a Steam concluirá o download pela internet."
                    : "A Seven Store vai baixar o aplicativo e suas dependências de um repositório assinado. É necessário acesso à internet."
                wrapMode: Text.WordWrap
            }
            Caption {
                Layout.fillWidth: true; visible: Catalog.live
                text: download.updating ? "Nesta sessão Live, a atualização será perdida ao reiniciar."
                                       : "Nesta sessão Live, o aplicativo será perdido ao reiniciar."
                color: root.warning
                wrapMode: Text.WordWrap
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight; spacing: 9
                ActionButton { id: cancelDownload; text: "Cancelar"; onClicked: download.reject() }
                ActionButton {
                    visible: download.updating
                    text: "Abrir agora"
                    enabled: !Catalog.launching
                    onClicked: {
                        download.reject()
                        Catalog.launch(download.app.id)
                    }
                }
                ActionButton {
                    text: download.updating ? "Atualizar" : "Baixar e instalar"
                    primary: true; enabled: !root.busy
                    onClicked: download.accept()
                }
            }
        }
        onOpened: cancelDownload.forceActiveFocus(Qt.TabFocusReason)
        onAccepted: {
            if (!app || root.busy) return
            if (steam) {
                if (Catalog.live || Steam.state !== "install") return
                root.steamFeedback = true
                root.notify("")
                Steam.prepare()
            } else if (updating) Catalog.update(app.id)
            else Catalog.install(app.id)
        }
    }
    Dialogs.FileDialog {
        acceptLabel: "Abrir"
        rejectLabel: "Cancelar"
        id: installer
        title: "Escolha o instalador"
        fileMode: Dialogs.FileDialog.OpenFile
        nameFilters: ["Instaladores Windows (*.exe *.msi *.EXE *.MSI)"]
        onAccepted: confirm.open()
    }

    Dialog {
        id: confirm
        title: "Iniciar este instalador?"
        modal: true
        focus: true
        anchors.centerIn: parent
        width: Math.min(root.width - 32, 470)
        padding: 22
        background: Rectangle { color: root.surface; radius: 15; border.color: root.line }
        header: Item {}
        contentItem: ColumnLayout {
            spacing: 14
            Caption { text: confirm.title; font.pixelSize: 19; font.bold: true }
            Caption {
                Layout.fillWidth: true
                text: installer.selectedFile.toString()
                wrapMode: Text.WrapAnywhere
                maximumLineCount: 4
                elide: Text.ElideMiddle
                color: root.muted
            }
            Caption {
                Layout.fillWidth: true
                text: "O programa terá acesso aos seus arquivos. Continue apenas se confiar na origem."
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                ActionButton { id: cancel; text: "Cancelar"; onClicked: confirm.reject() }
                ActionButton { text: "Iniciar"; primary: true; onClicked: confirm.accept() }
            }
        }
        onOpened: cancel.forceActiveFocus(Qt.TabFocusReason)
        onAccepted: {
            if (SevenSystem.installWindows(installer.selectedFile))
                root.notify("Solicitação enviada ao Wine. Aguarde a janela do instalador.")
        }
    }

}
