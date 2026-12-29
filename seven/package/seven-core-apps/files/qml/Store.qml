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
    readonly property bool busy: installing || preparingSteam
    property bool initialList: Catalog.available
    readonly property bool placeholders: initialList && page !== "Seven OS"
    readonly property var steamApp: ({
        id: "steam", title: "Steam", category: "Jogos",
        description: "Cliente oficial da Valve para jogar e acessar sua biblioteca.",
        steam: true
    })
    // Steam has its own installer and must never be dispatched to the package catalog.
    readonly property var storeApps: {
        if (!Catalog.available || !Catalog.apps.length) return []
        const apps = Catalog.apps
        // Order only entries returned by the service. Some publishers may not
        // offer an official package for the current system.
        const first = ["discord", "anydesk", "teamviewer", "seven-desk", "code",
                       "brave-browser", "google-chrome-stable"]
        const promoted = first.map(id => apps.find(app => app.id === id)).filter(app => !!app)
        return [steamApp].concat(promoted, apps.filter(app => app.id !== "steam" && !first.includes(app.id)))
    }
    readonly property bool installing: Catalog.operation === "install" || Catalog.operation === "update"
    readonly property var activeApp: storeApps.find(app => app.id === Transfer.packageId) || null
    property bool suggestions: false
    readonly property int updates: Catalog.apps.filter(app => app.updateAvailable).length
    readonly property bool dialogOpen: confirm.visible || installer.visible
    readonly property var categories: [
        ["Produtividade", "edit"], ["Multimídia", "play"], ["Criação", "palette"],
        ["Internet", "globe"], ["Utilitários", "grid"], ["Jogos", "star"]
    ]
    readonly property var nativeApps: [
        { title: "Seven Browser", description: "Navegue na web e organize seus favoritos.", command: "seven-browser" },
        { title: "Seven Mail", description: "Leia e escreva e-mails ou abra arquivos .eml.", command: "seven-mail" },
        { title: "Seven Guard", description: "Confira o antivírus, a quarentena e o firewall.", command: "seven-guard" },
        { title: "Jogos", description: "Prepare a Steam e acesse sua biblioteca de jogos.", command: "seven-games" },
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
    readonly property var searchAliases: ({
        "anydesk": "any desk", "teamviewer": "team viewer",
        "seven-desk": "sevendesk", "code": "vs code vscode vs-code",
        "brave-browser": "brave browser bravebrowser navegador brave",
        "google-chrome-stable": "googlechrome chrome stable navegador chrome"
    })
    readonly property var items: {
        if (placeholders) return []
        const store = Transfer.packageId ? storeApps.filter(app => app.id !== Transfer.packageId) : storeApps
        if (suggestions && activeApp) {
            const same = store.filter(app => app.category === activeApp.category)
            return same.concat(store.filter(app => app.category !== activeApp.category))
        }
        let list
        if (page === "Descobrir") list = query ? store.concat(nativeApps) : store
        else if (page === "Seven OS") list = nativeApps
        else if (page === "Instalados") list = store.concat(nativeApps).filter(app => installed(app))
        else list = store.filter(app => app.category === page)
        return !query ? list : list.filter(app => normalize([
            app.title, app.description, app.id || "", app.category || "Seven OS", searchAliases[app.id] || ""
        ].join(" ")).includes(query))
    }
    readonly property var highlights: ["steam", "discord", "vlc", "inkscape", "libreoffice-writer"].map(
        id => storeApps.find(app => app.id === id)).filter(app => !!app)
    readonly property var featured: highlights[featuredIndex] || null
    readonly property bool showFeature: !Transfer.packageId && !busy && page === "Descobrir" && !query && !!featured && width >= 720 && height >= 510

    function byteSize(bytes) {
        const units = ["B", "KB", "MB", "GB", "TB"]
        let magnitude = 0
        while (bytes >= 1000 && magnitude < units.length - 1) {
            bytes /= 1000
            magnitude++
        }
        const decimals = bytes < 10 && bytes % 1 ? 1 : 0
        return bytes.toLocaleString(Qt.locale("pt_BR"), "f", decimals) + " " + units[magnitude]
    }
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
        if (app.available === false) return false
        if (app.steam) return Steam.state === "ready" || (!busy && !["idle", "status", "launch"].includes(Steam.state))
        if (app.command) return installed(app)
        if (app.updateAvailable) return !busy && !Catalog.launching
        if (app.installed) return !Catalog.launching && app.id !== Catalog.currentId
        return !busy
    }
    function actionText(app) {
        if (app.available === false) return "Indisponível"
        if (app.steam) {
            if (Steam.state === "ready") return "Abrir"
            if (Steam.state === "launch") return "Em uso"
            return "Instalar"
        }
        if (app.command) return installed(app) ? "Abrir" : "Ausente"
        if (app.id === Catalog.launching) return "Abrindo…"
        if (app.updateAvailable) return "Atualizar"
        return app.installed ? "Abrir" : "Instalar"
    }
    function notify(message, error) {
        dismiss.stop()
        failed = !!error
        notice = message
        if (message) dismiss.restart()
    }
    function choose(app) {
        if (!app || !actionable(app)) return
        if (app.steam && Catalog.live && !installed(app)) {
            notify("Para instalar a Steam, inicie o Seven OS instalado em disco.", true)
        } else if (app.steam && Steam.state === "error") {
            notify(Steam.message, true)
        } else if (app.steam && Steam.state === "install") {
            notify("")
            Steam.prepare()
        } else if (app.steam && installed(app)) {
            notify("Abrindo a Steam… Para encerrar, saia pelo cliente da Valve.")
            Steam.launch()
        } else if (app.command) {
            if (SevenSystem.launch(app.command)) notify("Abrindo " + app.title + "…")
        } else if (app.updateAvailable) {
            Catalog.update(app.id)
        } else if (app.installed) {
            Catalog.launch(app.id)
        } else if (!app.steam) {
            Catalog.install(app.id)
        }
    }
    function selectPage(name) {
        suggestions = false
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

    Component.onCompleted: if (Catalog.available) {
        Catalog.load()
        Steam.refresh()
    }
    onClosing: close => {
        if (installing || preparingSteam || Steam.state === "launch" || confirm.downloading) {
            close.accepted = false
            showMinimized()
        }
    }
    Shortcut { sequence: "Ctrl+F"; enabled: !root.dialogOpen; onActivated: root.focusSearch() }
    Shortcut { sequence: "Ctrl+O"; enabled: !root.dialogOpen; onActivated: root.selectInstaller() }
    Timer { id: dismiss; interval: root.failed ? 12000 : 4800; onTriggered: root.notice = "" }
    Connections {
        target: SevenSystem
        function onOperationFailed(message) { root.notify(message, true) }
    }
    Connections {
        target: Transfer
        property string previousId: ""
        function onChanged() {
            if (previousId === Transfer.packageId) return
            previousId = Transfer.packageId
            root.suggestions = !!previousId
            if (previousId) {
                root.notify("")
                search.clear()
                Qt.callLater(function() { grid.positionViewAtBeginning() })
            }
        }
    }
    Connections {
        target: Steam
        // A background status check, including one after the client closes,
        // must never surface its storage requirements as an installation error.
        property string previousState: ""
        function onChanged() {
            const previous = previousState
            previousState = Steam.state
            if (previous === "prepare" && (Steam.state === "ready" || Steam.state === "error"))
                root.notify(Steam.message, Steam.state === "error")
            else if (previous === "launch" && Steam.state === "error")
                root.notify("Não foi possível abrir a Steam.", true)
        }
    }
    Connections {
        target: Catalog
        function onAppsChanged() {
            if (root.featuredIndex >= root.highlights.length) root.featuredIndex = 0
        }
        function onResult(operation, success, message) {
            if (operation === "list") root.initialList = false
            else if (!["install", "update", "launch"].includes(operation)) return
            else if (!success) root.notify(message, true)
            else if (operation === "install") root.notify(message || "Aplicativo instalado.")
            else if (operation === "launch") root.notify(message || "Abrindo aplicativo…")
            else if (operation === "update") root.notify(message || "Aplicativo atualizado.")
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
            GradientStop {
                position: 1
                color: root.featured ? ({"steam": "#166fa2", "discord": "#4449b8", "vlc": "#0f727b",
                                         "inkscape": "#5842a1", "libreoffice-writer": "#1d64a3"})[root.featured.id] : "#126183"
            }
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
                rotation: root.featured && (root.featured.steam || root.featured.id === "discord") ? 0 : 10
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
                onTextEdited: root.suggestions = false
                onTextChanged: {
                    grid.currentIndex = root.items.length ? 0 : -1
                    grid.positionViewAtBeginning()
                }
                // A search alone must not install applications.
                onAccepted: if (grid.count) {
                    const first = root.items[0]
                    if (root.installed(first) && !first.updateAvailable) root.choose(first)
                    else grid.forceActiveFocus(Qt.TabFocusReason)
                }
                Keys.onDownPressed: if (grid.count) grid.forceActiveFocus(Qt.TabFocusReason)
                Keys.onEscapePressed: clear()
            }
            Item { Layout.fillWidth: true }
            Caption {
                visible: root.updates > 0
                text: root.updates === 1 ? "1 atualização" : root.updates + " atualizações"
                color: root.muted
                font.pixelSize: 13
            }
        }

        Rectangle {
            id: status
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(51, statusLabel.implicitHeight + 24)
            visible: !root.busy && !!root.notice
            color: root.failed ? Qt.alpha("#fa9850",.13) : Qt.alpha(root.accent,.11)
            radius: 11
            Accessible.role: Accessible.AlertMessage
            Accessible.name: statusLabel.text
            Caption {
                id: statusLabel
                x: 14; width: parent.width - 57
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: 13
                color: root.failed ? root.warning : root.ink
                text: root.notice
                maximumLineCount: root.compact ? 3 : 5
                wrapMode: Text.Wrap
            }
            IconButton {
                visible: !root.busy
                text: "Fechar aviso"; symbol: "close"
                anchors.right: parent.right; anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                onClicked: root.notify("")
            }
        }

        Item {
            id: transferPanel
            visible: !!Transfer.packageId
            Layout.fillWidth: true
            Layout.rightMargin: 10
            Layout.preferredHeight: body.implicitHeight + (root.compact ? 3 : 8)
            readonly property color blue: root.light ? "#1857b5" : "#81b9ff"
            readonly property bool measured: Transfer.total > 0 && Transfer.phase === "download"
            readonly property real fraction: measured ? Transfer.received / Transfer.total : 0
            readonly property string detail: {
                if (Transfer.cancelling) return "Cancelando…"
                if (measured) return Math.floor(fraction * 100) + "% de " + root.byteSize(Transfer.total)
                if (Transfer.phase === "download") return "Baixando…"
                if (Transfer.phase === "installing") return Catalog.operation === "update" ? "Aplicando atualização" : "Instalando…"
                return Catalog.operation === "update" ? "Preparando atualização…" : "Preparando instalação…"
            }
            ColumnLayout {
                id: body
                anchors.fill: parent
                anchors.topMargin: root.compact ? 3 : 8
                spacing: root.compact ? 11 : 15
                RowLayout {
                    Layout.fillWidth: true
                    Layout.leftMargin: 3
                    Layout.rightMargin: 3
                    spacing: root.compact ? 12 : 20
                    Item {
                        id: medallion
                        Layout.preferredWidth: root.compact ? 64 : 82
                        Layout.preferredHeight: Layout.preferredWidth
                        Canvas {
                            id: ring
                            anchors.fill: parent
                            property real amount: transferPanel.measured ? transferPanel.fraction : -1
                            property color stroke: root.light ? "#1e72e6" : "#5ca6ff"
                            onAmountChanged: requestPaint()
                            onStrokeChanged: requestPaint()
                            onVisibleChanged: if (visible) requestPaint()
                            onPaint: {
                                const c = getContext("2d")
                                const r = width / 2
                                const pen = width > 70 ? 5 : 4
                                const radius = r - pen / 2 - 1
                                const start = -Math.PI / 2
                                c.clearRect(0, 0, width, height)
                                c.lineCap = "round"
                                c.lineWidth = pen
                                c.strokeStyle = Qt.alpha(stroke, .21)
                                c.beginPath()
                                c.arc(r, r, radius, 0, Math.PI * 2)
                                c.stroke()
                                if (amount !== 0) {
                                    c.strokeStyle = stroke
                                    c.beginPath()
                                    c.arc(r, r, radius, start, start + Math.PI * 2 * (amount < 0 ? .26 : amount))
                                    c.stroke()
                                }
                            }
                            RotationAnimation on rotation {
                                running: transferPanel.visible && ring.amount < 0
                                from: 0; to: 360
                                duration: 1150
                                loops: Animation.Infinite
                                onRunningChanged: if (!running) ring.rotation = 0
                            }
                        }
                        Image {
                            anchors.centerIn: parent
                            width: Math.round(parent.width * .67); height: width
                            sourceSize: Qt.size(136, 136)
                            source: root.activeApp ? root.icon(root.activeApp) : ""
                            fillMode: Image.PreserveAspectFit
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: root.compact ? 3 : 5
                        Caption {
                            Layout.fillWidth: true
                            text: root.activeApp ? root.activeApp.title : Transfer.packageId
                            font.pixelSize: root.compact ? 19 : 24
                            font.bold: true
                        }
                        Caption {
                            Layout.fillWidth: true
                            text: transferPanel.detail
                            color: transferPanel.blue
                            font.pixelSize: root.compact ? 13 : 16
                            font.weight: Font.DemiBold
                            Accessible.name: text
                        }
                    }
                    ActionButton {
                        id: cancelTransfer
                        visible: Transfer.cancellable
                        text: "Cancelar"
                        Accessible.name: "Cancelar o download"
                        implicitHeight: root.compact ? 34 : 38
                        background: Rectangle {
                            color: Qt.alpha(transferPanel.blue, cancelTransfer.down ? .24 : cancelTransfer.hovered ? .16 : .07)
                            border.color: cancelTransfer.visualFocus ? root.ink : Qt.alpha(transferPanel.blue, .57)
                            radius: height / 2
                        }
                        onClicked: Transfer.cancel()
                    }
                }
                Caption {
                    Layout.fillWidth: true
                    visible: !!Transfer.warning
                    text: Transfer.warning
                    color: root.warning
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                }
                Switch {
                    id: autoOpen
                    Layout.fillWidth: true
                    padding: 0
                    leftPadding: root.compact ? 12 : 17
                    rightPadding: leftPadding
                    implicitHeight: root.compact ? 49 : 58
                    background: Rectangle {
                        radius: root.compact ? 13 : 16
                        color: Qt.alpha(transferPanel.blue, autoOpen.hovered ? .14 : .085)
                    }
                    text: "Abrir automaticamente ao concluir"
                    Accessible.name: text
                    checked: Transfer.autoOpen
                    enabled: !Transfer.cancelling
                    opacity: enabled ? 1 : .5
                    hoverEnabled: true
                    onToggled: Transfer.autoOpen = checked
                    indicator: Rectangle {
                        implicitWidth: 45; implicitHeight: 26
                        anchors.right: parent.right
                        anchors.rightMargin: autoOpen.rightPadding
                        anchors.verticalCenter: parent.verticalCenter
                        radius: height / 2
                        color: autoOpen.checked ? "#2378ee" : root.light ? "#c2cee1" : "#485f7e"
                        border.color: autoOpen.visualFocus ? root.ink : "transparent"
                        border.width: 2
                        Rectangle {
                            x: autoOpen.checked ? 22 : 4
                            anchors.verticalCenter: parent.verticalCenter
                            width: 19; height: width; radius: width / 2
                            color: "#ffffff"
                            Behavior on x { NumberAnimation { duration: 130 } }
                        }
                    }
                    contentItem: RowLayout {
                        spacing: 10
                        Image {
                            source: "qrc:/seven/store/bolt.svg"
                            Layout.preferredHeight: 21; Layout.preferredWidth: 21
                            sourceSize: Qt.size(48, 48)
                        }
                        Caption {
                            Layout.fillWidth: true
                            Layout.rightMargin: 54
                            text: autoOpen.text
                            font.pixelSize: root.compact ? 13 : 15
                            font.weight: Font.Medium
                        }
                    }
                }
            }
        }

        // Reserve the catalog area until the first local list arrives. Background
        // refreshes keep the loaded cards in place, including their controls.
        Grid {
            id: skeleton
            visible: root.placeholders
            Layout.fillWidth: true
            Layout.fillHeight: true
            Accessible.ignored: true
            clip: true
            columns: width >= 1000 ? 3 : width >= 651 ? 2 : 1
            spacing: 10
            Repeater {
                model: skeleton.visible ? skeleton.columns * Math.max(1, Math.floor(skeleton.height / 112)) : 0
                delegate: Rectangle {
                    required property int index
                    width: Math.floor(skeleton.width / skeleton.columns) - 10
                    height: 102
                    radius: 15
                    color: root.surface
                    border.color: root.line
                    Rectangle { x: 15; y: 14; width: 42; height: 42; radius: 12; color: root.line }
                    Rectangle { x: 70; y: 18; width: parent.width * (.28 + parent.index % 3 * .05); height: 13; radius: 6; color: root.line }
                    Rectangle { x: 70; y: 39; width: parent.width * .19; height: 9; radius: 4; color: root.line }
                    Rectangle { x: 15; y: 72; width: parent.width * .72; height: 10; radius: 5; color: root.line }
                }
            }
        }
        GridView {
            id: grid
            visible: !root.placeholders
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
                        text: root.suggestions ? "Sugestões para você" : root.query ? "Resultados da busca"
                            : root.page === "Descobrir" ? "Todos os aplicativos" : root.page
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
                    if (openOnly) root.choose(modelData)
                    else grid.forceActiveFocus(Qt.MouseFocusReason)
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
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: 12
                        font.bold: true
                    }
                    Caption {
                        x: 67; y: 36
                        width: badge.x - x - 4
                        text: tile.modelData.category || "Seven OS"
                        font.pixelSize: 12; color: root.muted
                    }
                    ActionButton {
                        id: badge
                        y: 15; height: 31; width: Math.max(67, implicitWidth)
                        anchors.right: parent.right; anchors.rightMargin: 13
                        primary: !tile.openOnly
                        enabled: root.actionable(tile.modelData)
                        text: tile.text
                        Accessible.name: text + " " + tile.modelData.title
                        onClicked: root.choose(tile.modelData)
                    }
                    Caption {
                        x: 16; y: 61; width: parent.width - 32
                        text: tile.modelData.description
                        font.pixelSize: 13; color: root.muted
                        maximumLineCount: 2
                        wrapMode: Text.WordWrap
                    }
                }
            }
            Column {
                visible: !grid.count && !root.suggestions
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
                    text: root.query ? "Tente outro termo ou limpe a pesquisa." : "Consulte outra categoria."
                    color: root.muted
                }
            }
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
        title: "Apps Windows"
        readonly property bool downloading: SevenSystem.visualCppProgress >= 0
        property string resultMessage: ""
        property bool error: false
        closePolicy: downloading ? Popup.NoAutoClose : Popup.CloseOnEscape
        modal: true
        focus: true
        anchors.centerIn: parent
        width: Math.min(root.width - 32, 490)
        padding: root.compact ? 14 : 22
        background: Rectangle { color: root.surface; radius: 15; border.color: root.line }
        header: Item {}
        contentItem: ColumnLayout {
            spacing: root.compact ? 9 : 14
            Caption { text: confirm.title; font.pixelSize: 19; font.bold: true }
            Caption {
                Layout.fillWidth: true
                text: decodeURIComponent(installer.selectedFile.toString().split("/").pop())
                wrapMode: Text.WrapAnywhere
                maximumLineCount: 1
                elide: Text.ElideMiddle
                color: root.muted
            }
            ComboBox {
                id: runtime
                visible: SevenSystem.hasWindowsComponents
                Layout.fillWidth: true
                enabled: !confirm.downloading
                Accessible.name: "Ação para o aplicativo"
                model: ["Iniciar com Wine", "Microsoft Visual C++ · 32 bits", "Microsoft Visual C++ · 64 bits"]
                onActivated: confirm.resultMessage = ""
                palette.button: root.surface
                palette.buttonText: root.ink
                palette.text: root.ink
                palette.base: root.surface
                palette.window: root.surface
                palette.windowText: root.ink
            }
            Caption {
                visible: SevenSystem.hasWindowsComponents
                Layout.fillWidth: true
                text: runtime.currentIndex === 0
                    ? "Inclui Wine Mono para aplicativos .NET Framework e bibliotecas do Visual C++ de 32 e 64 bits."
                    : "O instalador oficial da Microsoft será baixado e verificado pelo Seven Guard para uso com este aplicativo."
                color: root.muted
                wrapMode: Text.Wrap
            }
            Caption {
                Layout.fillWidth: true
                text: confirm.downloading ? (SevenSystem.visualCppProgress < 100
                    ? "Preparando Visual C++ · " + SevenSystem.visualCppProgress + "%"
                    : "Siga as instruções do instalador da Microsoft.")
                    : confirm.resultMessage || (runtime.currentIndex === 0
                        ? "O programa terá acesso aos seus arquivos. Continue apenas se confiar na origem."
                        : "Escolha a versão que corresponde ao programa. Os termos aparecerão no instalador.")
                color: confirm.resultMessage && confirm.error ? root.warning : root.ink
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                ActionButton {
                    id: cancel
                    text: confirm.downloading ? "Minimizar" : "Cancelar"
                    onClicked: confirm.downloading ? root.showMinimized() : confirm.reject()
                }
                ActionButton {
                    visible: !confirm.downloading
                    text: runtime.currentIndex === 0 ? "Iniciar" : "Baixar e abrir"
                    primary: true
                    onClicked: {
                        if (runtime.currentIndex === 0) confirm.accept()
                        else {
                            confirm.resultMessage = ""
                            SevenSystem.installVisualCpp(installer.selectedFile, runtime.currentIndex === 1 ? "x86" : "x64")
                        }
                    }
                }
            }
        }
        onOpened: {
            runtime.currentIndex = 0
            resultMessage = ""
            cancel.forceActiveFocus(Qt.TabFocusReason)
        }
        Connections {
            target: SevenSystem
            function onVisualCppFinished(message, failed) {
                if (!failed) runtime.currentIndex = 0
                confirm.error = failed
                confirm.resultMessage = message
            }
        }
        onAccepted: {
            if (SevenSystem.installWindows(installer.selectedFile))
                root.notify("Solicitação enviada ao Wine. Aguarde a janela do instalador.")
        }
    }

}
