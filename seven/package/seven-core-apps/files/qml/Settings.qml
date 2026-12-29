pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    width: 940
    height: 656
    minimumWidth: 590
    minimumHeight: 380
    visible: true
    title: "Configurações"
    color: light ? "#f7f9fc" : "#0f172b"

    readonly property bool light: SevenSystem.lightTheme
    readonly property color sidebar: light ? "#e9eff7" : "#0a1122"
    readonly property color card: light ? "#ffffff" : "#192640"
    readonly property color line: light ? "#d9e1ed" : "#324467"
    readonly property color ink: light ? "#172338" : "#f4f7ff"
    readonly property color muted: light ? "#51627b" : "#b6c5e0"
    readonly property color accent: SevenSystem.accent
    readonly property color activeInk: light ? Qt.darker(accent, 2) : accent
    readonly property color selected: Qt.alpha(accent, light ? 0.24 : 0.13)
    readonly property color hover: Qt.alpha(ink, 0.06)
    readonly property bool narrow: width < 725
    readonly property bool compact: height < 470
    readonly property bool fitAppearance: page === 1 && height < 725
    readonly property int pad: compact ? 9 : narrow || fitAppearance ? 12 : 16
    readonly property int gap: compact ? 7 : narrow || fitAppearance ? 9 : 13
    readonly property string computer: SevenSystem.hostname === "(none)" ? "Seven" : SevenSystem.hostname
    readonly property string audioSummary: SevenSystem.desktopVolume < 0 ? "Saída indisponível"
        : SevenSystem.desktopMuted ? "Silenciado" : "Volume em " + SevenSystem.desktopVolume + "%"
    readonly property string wifiSummary: SevenSystem.desktopWifi < 0 ? "Estado indisponível"
        : SevenSystem.desktopWifi === 1 ? "Ativado" : "Desativado"
    readonly property var activeInterface: SevenSystem.networkInterfaces.find(device => device.active && device.addresses)
    readonly property var sections: [
        { name: "Sistema", icon: "system", details: "Memória, disco, armazenamento, processador, monitor, energia, desligar e reiniciar", terms: "ram cpu hd ssd controles bluetooth usb joystick gamepad", view: systemView },
        { name: "Personalização", icon: "palette", details: "Tema claro ou escuro, cor, papel de parede, relógio, atalhos e aplicativos fixados", terms: "fixar desafixar fundo cores", view: appearanceView },
        { name: "Tela", icon: "display", details: "Monitor, resolução, orientação, escala e tamanho dos ícones", terms: "exibição plataforma gráfica", view: displayView },
        { name: "Som", icon: "sound", details: "Áudio, volume e modo silencioso", terms: "mudo silenciar", view: audioView },
        { name: "Rede e Internet", icon: "wifi", details: "Wi-Fi, interfaces e endereços IP", view: networkView },
        { name: "Aplicativos", icon: "apps", details: "Seven Browser, Seven Mail, jogos, Steam, loja e compatibilidade com Windows", terms: "email e-mail correio mensagens mailto eml padrões", view: appsView },
        { name: "Privacidade", icon: "user", details: "Histórico de aplicativos recentes, conta, pasta pessoal e navegação privada", view: privacyView },
        { name: "Atualizações", icon: "download", details: "Versão instalada e atualizações do sistema", view: updatesView },
        { name: "Sobre", icon: "info", details: "Computador, arquitetura, kernel e tempo ligado", view: aboutView },
        { name: "Seven Guard", icon: "seven-guard", details: "Central de Segurança, antivírus, quarentena, firewall, rede, portas e regras", terms: "vírus malware privacidade proteção bloquear IP navegador conexões automático exceções temporárias perfil atividade histórico auditoria UID", view: guardView }
    ]
    property int page: Qt.application.arguments.includes("--guard") ? 9
        : Qt.application.arguments.includes("--display") ? 2
        : Qt.application.arguments.includes("--personalize") ? 1 : 0
    readonly property string query: normalize(search.text)
    readonly property var matches: sections.filter(section => {
        const terms = normalize(section.name + " " + section.details + " " + (section.terms || "")).split(/[^a-z0-9]+/)
        return query.split(/\s+/).every(word => terms.some(term => term.startsWith(word)))
    })

    function normalize(text) {
        return text.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f-]/g, "")
    }
    function wallpaperSource(name) {
        return "qrc:/seven/wallpapers/" + name + (name === "aurora" ? ".svg" : ".jpg")
    }
    function togglePinned(program) {
        const pinned = SevenSystem.pinnedApps.slice()
        const index = pinned.indexOf(program)
        if (index < 0) pinned.push(program)
        else pinned.splice(index, 1)
        SevenSystem.pinnedApps = pinned
    }
    function selectPage(index) {
        if (index < 0 || index >= sections.length) return
        search.clear()
        search.focus = false
        page = index
        content.contentItem.contentY = 0
        updateStatus()
    }
    function updateStatus() {
        if (page === 0 || page === 8) SevenSystem.refresh()
        if (page === 0 || page === 4) SevenSystem.refreshInterfaces()
    }

    Component.onCompleted: updateStatus()
    Timer {
        interval: 6000
        repeat: true
        running: root.visible && !root.query && (root.page === 0 || root.page === 4 || root.page === 8)
        onTriggered: root.updateStatus()
    }
    Shortcut { sequence: StandardKey.Find; onActivated: { search.forceActiveFocus(); search.selectAll() } }
    Shortcut { sequence: "Alt+Left"; onActivated: root.selectPage(0) }

    component Caption: Text {
        color: root.ink
        font.family: "Cantarell"
        font.pixelSize: root.narrow ? 13 : 14
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }
    component Note: Caption {
        Layout.fillWidth: true
        color: root.muted
        font.pixelSize: root.narrow ? 12 : 13
    }
    component Heading: Caption {
        Layout.fillWidth: true
        font.weight: Font.DemiBold
        font.pixelSize: root.narrow ? 14 : 16
    }
    component Glyph: Image {
        property string name
        property int size: 20
        property bool dark: root.light && !name.startsWith("seven")
        source: name ? "qrc:/seven/icons/" + name + (dark ? "-dark" : "") + ".svg" : ""
        sourceSize: Qt.size(size * 2, size * 2)
        width: size
        height: size
        Layout.preferredWidth: size
        Layout.preferredHeight: size
        fillMode: Image.PreserveAspectFit
    }
    component Panel: Rectangle {
        default property alias contents: stack.data
        Layout.fillWidth: true
        implicitHeight: stack.implicitHeight + root.pad * 2
        radius: 14
        color: root.card
        border.color: root.line
        ColumnLayout {
            id: stack
            x: root.pad
            y: root.pad
            width: parent.width - 2 * root.pad
            spacing: root.gap
        }
    }
    component Clickable: AbstractButton {
        hoverEnabled: true
        Keys.onReturnPressed: click()
    }
    component Action: Clickable {
        id: action
        property bool primary: false
        property bool danger: false
        opacity: enabled ? 1 : 0.50
        implicitWidth: label.implicitWidth + (root.narrow ? 18 : 26)
        implicitHeight: root.narrow ? 32 : 35
        background: Rectangle {
            radius: 9
            color: action.primary ? (action.hovered ? Qt.lighter(root.accent, 1.1) : root.accent)
                : action.down ? root.selected : action.hovered ? root.hover : "transparent"
            border.color: action.visualFocus ? root.activeInk : action.primary ? "transparent" : root.line
            border.width: action.visualFocus ? 2 : 1
        }
        contentItem: Caption {
            id: label
            text: action.text
            font.pixelSize: root.narrow ? 12 : 13
            font.weight: Font.DemiBold
            color: action.primary ? "#0f172b" : action.danger ? (root.light ? "#ae3042" : "#ffaaa8") : root.ink
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: Text.AlignHCenter
        }
    }
    component Toggle: Clickable {
        id: control
        required property bool value
        Accessible.role: Accessible.CheckBox
        Accessible.checkable: true
        Accessible.checked: value
        implicitWidth: 42
        implicitHeight: 30
        opacity: enabled ? 1 : 0.5
        Rectangle {
            anchors.centerIn: parent
            width: 40
            height: 23
            radius: 12
            color: control.value ? root.accent : (root.light ? "#8191ac" : "#4d5f78")
            border.color: control.visualFocus ? root.ink : "transparent"
            Rectangle {
                x: control.value ? 20 : 3
                y: 3
                width: 17
                height: 17
                radius: 9
                color: control.value ? "#0f172b" : "#ffffff"
            }
        }
    }
    component Setting: RowLayout {
        id: setting
        property string icon
        property string title
        property string description
        Layout.fillWidth: true
        spacing: root.narrow ? 9 : 13
        Glyph { visible: !!setting.icon; name: setting.icon; size: setting.icon.startsWith("seven") ? 35 : 22 }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Caption { Layout.fillWidth: true; text: setting.title; font.weight: Font.DemiBold }
            Note { text: setting.description; visible: !!text }
        }
    }
    component DesktopOptions: RowLayout {
        spacing: root.narrow ? 14 : 24
        Setting {
            Layout.preferredWidth: 1
            title: "Mostrar relógio"
            Toggle {
                Accessible.name: "Mostrar relógio"
                value: SevenSystem.showClock
                onClicked: SevenSystem.showClock = !value
            }
        }
        Setting {
            Layout.preferredWidth: 1
            title: "Mostrar atalhos"
            Toggle {
                Accessible.name: "Mostrar atalhos"
                value: SevenSystem.showShortcuts
                onClicked: SevenSystem.showShortcuts = !value
            }
        }
    }
    component Link: Clickable {
        id: link
        property string iconName
        property string description
        Layout.fillWidth: true
        implicitHeight: row.implicitHeight + 2 * root.pad
        implicitWidth: 1
        background: Rectangle {
            radius: 13
            color: link.down ? root.selected : link.hovered ? Qt.tint(root.card, root.hover) : root.card
            border.color: link.visualFocus ? root.activeInk : root.line
        }
        contentItem: Item {
            Setting {
                id: row
                anchors.verticalCenter: parent.verticalCenter
                x: root.pad
                width: parent.width - 2 * root.pad
                icon: link.iconName
                title: link.text
                description: link.description
                Glyph { name: "forward"; size: 16; opacity: 0.75 }
            }
        }
    }
    component Rule: Rectangle {
        Layout.fillWidth: true
        implicitHeight: 1
        color: root.line
    }
    component Fact: RowLayout {
        property string title
        property string value
        Layout.fillWidth: true
        spacing: 12
        Note { text: parent.title; Layout.fillWidth: false; Layout.preferredWidth: root.narrow ? 104 : 140 }
        Caption { text: parent.value; Layout.fillWidth: true; horizontalAlignment: Text.AlignRight }
    }

    Rectangle {
        id: navigation
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: root.narrow ? 161 : root.width < 900 ? 193 : 224
        color: root.sidebar
        Rectangle { width: 1; anchors.right: parent.right; height: parent.height; color: root.line }
        ColumnLayout {
            anchors.fill: parent
            anchors.margins: root.narrow ? 9 : 14
            spacing: root.compact ? 8 : 16
            RowLayout {
                Layout.topMargin: root.compact ? 0 : 6
                Layout.leftMargin: 4
                spacing: 8
                Glyph { name: "seven-settings"; size: root.narrow ? 22 : 28 }
                Heading { text: "Configurações"; font.pixelSize: root.narrow ? 15 : 18 }
            }
            TextField {
                id: search
                objectName: "settingsSearch"
                maximumLength: 100
                Layout.fillWidth: true
                Layout.preferredHeight: root.compact ? 32 : 37
                placeholderText: "Buscar ajustes"
                Accessible.name: "Buscar configurações"
                leftPadding: 31
                rightPadding: text ? 27 : 6
                selectByMouse: true
                color: root.ink
                placeholderTextColor: root.muted
                selectionColor: root.selected
                selectedTextColor: root.ink
                font.family: "Cantarell"
                font.pixelSize: root.narrow ? 12 : 13
                background: Rectangle {
                    color: root.card
                    radius: 10
                    border.color: search.activeFocus ? root.activeInk : root.line
                }
                Glyph { name: "search"; size: 15; x: 9; anchors.verticalCenter: parent.verticalCenter; opacity: 0.8 }
                Clickable {
                    anchors.right: parent.right
                    width: 27
                    height: parent.height
                    visible: !!search.text
                    Accessible.name: "Limpar busca"
                    Glyph { name: "close"; size: 14; anchors.centerIn: parent }
                    onClicked: { search.clear(); search.forceActiveFocus() }
                }
                onAccepted: if (root.matches.length) root.selectPage(root.sections.indexOf(root.matches[0]))
                Keys.onEscapePressed: clear()
            }
            ListView {
                id: categories
                Layout.fillHeight: true
                Layout.fillWidth: true
                clip: true
                spacing: root.compact ? 1 : 4
                model: root.sections
                currentIndex: root.page
                delegate: Clickable {
                    id: category
                    required property int index
                    required property var modelData
                    width: categories.width
                    height: root.compact ? 29 : Math.min(43, Math.max(33, (categories.height - 32) / 9))
                    readonly property bool selected: root.page === index && !root.query
                    text: modelData.name
                    onClicked: root.selectPage(index)
                    background: Rectangle {
                        radius: 9
                        color: category.selected ? root.selected : category.hovered ? root.hover : "transparent"
                        border.color: category.visualFocus ? root.activeInk : "transparent"
                        Rectangle {
                            width: 3; height: 15; radius: 2
                            anchors.verticalCenter: parent.verticalCenter
                            color: root.activeInk; visible: category.selected
                        }
                    }
                    contentItem: RowLayout {
                        spacing: root.narrow ? 8 : 12
                        Glyph { name: category.modelData.icon; size: root.narrow ? 17 : 19; Layout.leftMargin: 10 }
                        Caption {
                            text: category.text
                            color: category.selected ? root.activeInk : root.ink
                            font.weight: category.selected ? Font.DemiBold : Font.Normal
                            Layout.fillWidth: true
                        }
                    }
                }
                ScrollBar.vertical: ScrollBar {}
            }
            Setting {
                visible: root.height >= 575
                icon: "user"
                title: SevenSystem.desktopUser
                description: "Conta local"
                Layout.leftMargin: 9
                Layout.bottomMargin: 6
            }
        }
    }

    ColumnLayout {
        anchors.left: navigation.right
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.margins: root.narrow ? 14 : 24
        spacing: root.gap
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Clickable {
                id: back
                visible: root.page !== 0 && !root.query
                implicitWidth: 29
                implicitHeight: 29
                Accessible.name: "Voltar para Sistema"
                background: Rectangle {
                    radius: 9
                    color: back.hovered ? root.hover : root.card
                    border.color: back.visualFocus ? root.activeInk : root.line
                }
                Glyph { name: "back"; size: 16; anchors.centerIn: parent }
                onClicked: root.selectPage(0)
            }
            Heading {
                text: root.query ? "Resultados da busca" : root.sections[root.page].name
                font.pixelSize: root.narrow ? 22 : 26
            }
            Action {
                text: root.narrow ? "Central" : "Central de Segurança"
                objectName: "openGuardCenter"
                Accessible.name: "Abrir Central de Segurança e antivírus"
                visible: !root.query && root.page === 9
                primary: true
                onClicked: SevenSystem.launch("seven-guard-center")
            }
            Action {
                text: "Atualizar"
                visible: !root.query && (root.page === 3 || root.page === 4)
                onClicked: { SevenSystem.refreshDevices(); root.updateStatus() }
            }
        }
        ScrollView {
            id: content
            objectName: "settingsScroll"
            Layout.fillHeight: true
            Layout.fillWidth: true
            contentWidth: availableWidth
            contentHeight: pageLoader.implicitHeight
            ScrollBar.vertical: ScrollBar {
                policy: content.contentHeight > content.availableHeight ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
                contentItem: Rectangle { implicitWidth: 4; radius: 2; color: Qt.alpha(root.muted, 0.5) }
            }
            clip: true
            Loader {
                id: pageLoader
                width: content.availableWidth - 6
                sourceComponent: root.query ? resultsView : root.sections[root.page].view
                onLoaded: content.contentItem.contentY = 0
            }
        }
        Panel {
            visible: !!error.text
            RowLayout {
                Note { id: error; color: root.light ? "#a62038" : "#ffaaa8" }
                Action { text: "Fechar"; onClicked: error.text = "" }
            }
        }
    }

    Component {
        id: resultsView
        ColumnLayout {
            spacing: root.gap
            Note { visible: !root.matches.length; text: "Nenhuma configuração encontrada. Tente outra palavra." }
            Repeater {
                model: root.matches
                Link {
                    required property var modelData
                    iconName: modelData.icon
                    text: modelData.name
                    description: modelData.details
                    onClicked: root.selectPage(root.sections.findIndex(section => section.name === modelData.name))
                }
            }
        }
    }

    component Meter: Panel {
        id: meter
        required property string title
        required property string detail
        required property real percent
        required property string iconName
        Layout.preferredWidth: 1
        RowLayout {
            Glyph { name: meter.iconName; size: 16 }
            Caption { text: meter.title; font.weight: Font.DemiBold; Layout.fillWidth: true }
            Caption { text: Math.round(meter.percent) + "%"; color: root.activeInk; font.weight: Font.DemiBold }
        }
        Rectangle {
            Layout.fillWidth: true
            height: 6
            radius: 3
            color: root.line
            Rectangle {
                height: parent.height
                width: parent.width * Math.min(1, Math.max(0, meter.percent / 100))
                radius: 3
                color: root.accent
            }
        }
        Note { text: meter.detail }
    }

    Component {
        id: systemView
        ColumnLayout {
            spacing: root.gap
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: root.compact ? 65 : root.narrow ? 90 : 116
                radius: 15
                color: "#132338"
                Image {
                    anchors.fill: parent
                    source: root.wallpaperSource(SevenSystem.wallpaper)
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 1100
                    clip: true
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: "#f70a182d" }
                        GradientStop { position: 0.45; color: "#cf0c1a32" }
                        GradientStop { position: 1.0; color: "#0e0c1429" }
                    }
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: root.pad
                    spacing: root.pad
                    Glyph { name: "seven"; size: root.narrow ? 36 : 52 }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3
                        Heading {
                            text: root.computer
                            color: "#ffffff"
                            font.pixelSize: root.narrow ? 17 : 21
                            maximumLineCount: 1
                            elide: Text.ElideRight
                        }
                        Note { text: SevenSystem.osName; color: "#ecf5ff"; maximumLineCount: 1; elide: Text.ElideRight }
                        Note { text: "Ligado há " + SevenSystem.uptime; color: "#ccdbf0"; visible: !root.compact && !!SevenSystem.uptime }
                    }
                    Action {
                        text: "Detalhes"
                        primary: true
                        onClicked: root.selectPage(8)
                    }
                }
            }
            RowLayout {
                spacing: root.gap
                Meter {
                    visible: !root.narrow
                    title: "CPU"
                    iconName: "cpu"
                    percent: SevenSystem.cpuPercent
                    detail: SevenSystem.logicalProcessors === 1 ? "1 processador lógico"
                        : SevenSystem.logicalProcessors > 1 ? SevenSystem.logicalProcessors + " processadores lógicos" : SevenSystem.architecture
                }
                Meter { title: "Memória"; iconName: "memory"; percent: SevenSystem.memoryPercent; detail: SevenSystem.memoryUsage }
                Meter { title: "Disco"; iconName: "drive"; percent: SevenSystem.diskPercent; detail: SevenSystem.diskUsage }
            }
            RowLayout {
                spacing: root.gap
                Link {
                    Layout.preferredWidth: 1
                    iconName: root.activeInterface ? "network" : "wifi"
                    text: "Rede"
                    description: root.activeInterface ? root.activeInterface.name + " ativa" :
                        SevenSystem.desktopWifi < 0 ? "Sem conexão ativa" : "Wi-Fi " + root.wifiSummary.toLowerCase()
                    onClicked: root.selectPage(4)
                }
                Link {
                    Layout.preferredWidth: 1
                    iconName: "sound"
                    text: "Som"
                    description: root.audioSummary
                    onClicked: root.selectPage(3)
                }
            }
            Link {
                iconName: "seven-games"
                text: "Controles"
                description: "Conectar um controle por Bluetooth ou USB."
                onClicked: if (!SevenSystem.openGamepads()) error.text = "Não foi possível abrir os controles."
            }
            Link {
                iconName: "seven-monitor"
                text: "Monitor do sistema"
                description: "Acompanhar o uso de CPU, memória e disco."
                onClicked: SevenSystem.launch("seven-monitor")
            }
            Panel {
                Setting {
                    icon: "power"
                    title: "Energia"
                    enabled: !SevenSystem.powerPending
                    Action { text: "Reiniciar"; onClicked: power.ask(true) }
                    Action { text: "Desligar"; danger: true; onClicked: power.ask(false) }
                }
            }
        }
    }

    Component {
        id: appearanceView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Heading { text: "Papel de parede" }
                RowLayout {
                    spacing: root.gap
                    Repeater {
                        model: [{key: "aura", label: "Aura"}, {key: "laguna", label: "Laguna"}, {key: "horizonte", label: "Horizonte"}, {key: "aurora", label: "Aurora"}]
                        Clickable {
                            id: wallpaper
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            implicitHeight: Math.max(56, Math.min(root.fitAppearance ? 112 : 129, width * 0.6)) + 26
                            text: modelData.label
                            checked: SevenSystem.wallpaper === modelData.key
                            onClicked: SevenSystem.wallpaper = modelData.key
                            Rectangle {
                                width: parent.width
                                height: parent.height - 26
                                radius: 9
                                color: root.sidebar
                                border.color: wallpaper.checked ? root.activeInk : wallpaper.visualFocus ? root.ink : root.line
                                border.width: wallpaper.checked || wallpaper.visualFocus ? 2 : 1
                                Image {
                                    anchors.fill: parent
                                    anchors.margins: 4
                                    clip: true
                                    source: root.wallpaperSource(wallpaper.modelData.key)
                                    sourceSize.width: 448
                                    fillMode: Image.PreserveAspectCrop
                                }
                                Rectangle {
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    anchors.margins: 8
                                    visible: wallpaper.checked
                                    color: root.accent
                                    width: 20
                                    height: 20
                                    radius: 10
                                    Glyph { name: "check"; size: 14; dark: true; anchors.centerIn: parent }
                                }
                            }
                            Caption {
                                anchors.bottom: parent.bottom
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: wallpaper.text
                                color: wallpaper.checked ? root.activeInk : root.ink
                                font.weight: wallpaper.checked ? Font.DemiBold : Font.Normal
                            }
                        }
                    }
                }
            }
            Panel {
                Setting {
                    title: "Tema claro"
                    description: root.compact ? "" : SevenSystem.lightTheme ? "Fundos claros e texto escuro" : "Fundos escuros e texto claro"
                    Toggle {
                        Accessible.name: "Tema claro"
                        value: SevenSystem.lightTheme
                        onClicked: SevenSystem.lightTheme = !value
                    }
                }
                Rule {}
                Setting {
                    title: "Cor de destaque"
                    RowLayout {
                        spacing: 6
                        Repeater {
                            model: [{color: "#58d6c7", label: "Turquesa"}, {color: "#73aaff", label: "Azul"},
                                    {color: "#ac94ff", label: "Violeta"}, {color: "#ffad7c", label: "Pêssego"}]
                            Clickable {
                                id: swatch
                                required property var modelData
                                text: modelData.label
                                implicitWidth: 31
                                implicitHeight: 31
                                checked: SevenSystem.accent === modelData.color
                                onClicked: SevenSystem.accent = modelData.color
                                ToolTip.visible: hovered || visualFocus
                                ToolTip.text: text
                                background: Rectangle {
                                    radius: 16
                                    color: "transparent"
                                    border.color: swatch.checked || swatch.visualFocus ? root.ink : "transparent"
                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.margins: 3
                                        color: swatch.modelData.color
                                        radius: 13
                                        Glyph { name: "check"; size: 15; dark: true; anchors.centerIn: parent; visible: swatch.checked }
                                    }
                                }
                            }
                        }
                    }
                }
                Rule {}
                DesktopOptions {}
            }
            Panel {
                Heading { text: "Aplicativos fixados" }
                Note { text: "Selecione os aplicativos que aparecem na barra de tarefas." }
                GridLayout {
                    Layout.fillWidth: true
                    columns: root.narrow || root.width < 930 ? 2 : 3
                    rowSpacing: 8
                    columnSpacing: 8
                    Repeater {
                        model: [
                            { program: "seven-browser", name: "Seven Browser" },
                            { program: "seven-files", name: "Arquivos" },
                            { program: "seven-terminal", name: "Terminal" },
                            { program: "seven-games", name: "Jogos" },
                            { program: "seven-store", name: "Loja" },
                            { program: "seven-monitor", name: "Monitor" },
                            { program: "seven-settings", name: "Configurações" }
                        ]
                        Clickable {
                            id: pin
                            required property var modelData
                            readonly property bool pinned: SevenSystem.pinnedApps.includes(modelData.program)
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            implicitHeight: 38
                            text: modelData.name
                            Accessible.name: (pinned ? "Desafixar " : "Fixar ") + text
                            Accessible.checkable: true
                            Accessible.checked: pinned
                            onClicked: root.togglePinned(modelData.program)
                            background: Rectangle {
                                radius: 9
                                color: pin.pinned ? root.selected : pin.hovered ? root.hover : "transparent"
                                border.color: pin.visualFocus ? root.activeInk : root.line
                            }
                            contentItem: RowLayout {
                                spacing: 6
                                Glyph { name: pin.modelData.program; size: 22; Layout.leftMargin: 8 }
                                Caption { text: pin.text; Layout.fillWidth: true; font.pixelSize: root.narrow ? 12 : 13 }
                                Glyph { name: pin.pinned ? "check" : "plus"; size: 15; Layout.rightMargin: 8 }
                            }
                        }
                    }
                }
            }
        }
    }

    Component {
        id: displayView
        ColumnLayout {
            spacing: root.gap
            Panel {
                RowLayout {
                    spacing: root.pad
                    Rectangle {
                        Layout.preferredWidth: root.narrow ? 105 : 160
                        Layout.preferredHeight: width * 0.6
                        color: "#08111e"
                        radius: 7
                        Image {
                            anchors.fill: parent
                            anchors.margins: 5
                            clip: true
                            sourceSize.width: 350
                            source: root.wallpaperSource(SevenSystem.wallpaper)
                            fillMode: Image.PreserveAspectCrop
                        }
                    }
                    ColumnLayout {
                        Heading { text: [Screen.manufacturer, Screen.model].join(" ").trim() || "Tela atual" }
                        Note { text: Screen.width + " × " + Screen.height + " pixels lógicos" }
                    }
                }
                Rule {}
                Fact { title: "Orientação"; value: Screen.width >= Screen.height ? "Paisagem" : "Retrato" }
                Fact { title: "Escala da tela"; value: Math.round(Screen.devicePixelRatio * 100) + "%" }
                Fact { title: "Plataforma gráfica"; value: SevenSystem.platform }
            }
            Panel {
                Heading { text: "Área de trabalho" }
                DesktopOptions {}
                Rule {}
                Setting {
                    title: "Tamanho dos ícones"
                    RowLayout {
                        Repeater {
                            model: [{ label: "Pequenos", size: 32 }, { label: "Médios", size: 48 },
                                    { label: "Grandes", size: 64 }]
                            delegate: Action {
                                required property var modelData
                                text: modelData.label
                                primary: SevenSystem.desktopIconSize === modelData.size
                                Accessible.role: Accessible.RadioButton
                                Accessible.name: "Ícones " + text.toLowerCase()
                                Accessible.checked: primary
                                onClicked: SevenSystem.desktopIconSize = modelData.size
                            }
                        }
                    }
                }
            }
            Link {
                text: "Personalização"
                iconName: "palette"
                description: "Mudar o tema e o papel de parede."
                onClicked: root.selectPage(1)
            }
        }
    }

    Component {
        id: audioView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Setting {
                    icon: "sound"
                    title: "Saída de áudio padrão"
                    description: root.audioSummary
                }
                Rule {}
                Note {
                    visible: SevenSystem.desktopVolume < 0
                    text: "Verifique a saída de áudio e o serviço PipeWire antes de atualizar."
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: root.gap
                    visible: SevenSystem.desktopVolume >= 0
                    RowLayout {
                        Layout.fillWidth: true
                        Action {
                            text: "−5%"
                            Accessible.name: "Diminuir volume"
                            onClicked: SevenSystem.setDesktopVolume(Math.max(0, SevenSystem.desktopVolume - 5))
                        }
                        Slider {
                            id: volume
                            Layout.fillWidth: true
                            from: 0
                            to: 100
                            stepSize: 1
                            value: Math.max(0, SevenSystem.desktopVolume)
                            Accessible.name: "Volume"
                            onMoved: SevenSystem.setDesktopVolume(Math.round(value))
                            Connections {
                                target: SevenSystem
                                function onOperationFailed() {
                                    volume.value = Qt.binding(() => Math.max(0, SevenSystem.desktopVolume))
                                }
                            }
                            background: Rectangle {
                                x: volume.leftPadding
                                y: (volume.height - 6) / 2
                                width: volume.availableWidth
                                height: 6
                                radius: 3
                                color: root.line
                                Rectangle { width: parent.width * volume.visualPosition; height: 6; radius: 3; color: root.accent }
                            }
                            handle: Rectangle {
                                x: volume.leftPadding + volume.visualPosition * (volume.availableWidth - width)
                                y: (volume.height - height) / 2
                                implicitWidth: 18
                                implicitHeight: 18
                                radius: 9
                                color: root.accent
                                border.color: volume.visualFocus ? root.ink : root.activeInk
                            }
                        }
                        Action {
                            text: "+5%"
                            Accessible.name: "Aumentar volume"
                            onClicked: SevenSystem.setDesktopVolume(Math.min(100, SevenSystem.desktopVolume + 5))
                        }
                    }
                    Setting {
                        title: "Silenciar saída"
                        Toggle {
                            Accessible.name: "Silenciar saída"
                            value: SevenSystem.desktopMuted
                            onClicked: SevenSystem.toggleMute()
                        }
                    }
                }
            }
        }
    }

    Component {
        id: networkView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Setting {
                    icon: "wifi"
                    title: "Wi-Fi"
                    description: root.wifiSummary
                    Toggle {
                        Accessible.name: "Wi-Fi"
                        enabled: SevenSystem.desktopWifi >= 0
                        value: SevenSystem.desktopWifi === 1
                        onClicked: SevenSystem.toggleDesktopWifi()
                    }
                }
            }
            Heading { text: "Interfaces de rede" }
            Note {
                visible: !SevenSystem.networkInterfaces.length
                text: "Nenhuma interface de rede encontrada."
            }
            Repeater {
                model: SevenSystem.networkInterfaces
                Panel {
                    id: device
                    required property var modelData
                    Setting {
                        title: device.modelData.name
                        description: device.modelData.addresses || "Sem endereço IP"
                        Caption {
                            text: device.modelData.active ? "Ativa" : "Inativa"
                            color: device.modelData.active ? root.activeInk : root.muted
                        }
                    }
                }
            }
        }
    }

    Component {
        id: appsView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Setting {
                    title: "Seven Browser"
                    description: "Navegador de fábrica"
                    icon: "seven-browser"
                    Action {
                        text: "Nova janela"
                        enabled: SevenSystem.isInstalled("seven-browser")
                        onClicked: SevenSystem.openBrowser("", true)
                    }
                }
                Rule {}
                Fact { title: "Atalho no teclado"; value: "Ctrl + Alt + B" }
            }
            Panel {
                Setting {
                    title: "Seven Mail"
                    description: "Aplicativo de e-mail de fábrica"
                    icon: "seven-mail"
                    Action {
                        text: "Abrir"
                        Accessible.name: "Abrir Seven Mail"
                        enabled: SevenSystem.isInstalled("seven-mail")
                        onClicked: SevenSystem.launch("seven-mail")
                    }
                }
                Rule {}
                Fact { title: "Associações"; value: "Links mailto e mensagens .eml" }
            }
            Link {
                text: "Jogos"
                iconName: "seven-games"
                description: "Ver os jogos instalados pela Steam  ·  Super + G"
                onClicked: SevenSystem.launch("seven-games")
            }
            Link {
                text: "Loja"
                iconName: "seven-store"
                description: "Instalar e atualizar aplicativos."
                onClicked: SevenSystem.launch("seven-store")
            }
            Panel {
                Setting {
                    title: "Programas do Windows"
                    icon: "windows"
                    description: SevenSystem.wineInstalled ? "Wine instalado. A compatibilidade varia conforme o programa."
                        : "O Wine não está disponível nesta imagem."
                }
            }
        }
    }
    Component {
        id: privacyView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Setting {
                    icon: "clock"
                    title: "Lembrar aplicativos recentes"
                    description: "Desativar apaga a lista e pausa o registro."
                    Toggle {
                        Accessible.name: "Lembrar aplicativos recentes"
                        value: SevenSystem.rememberApps
                        onClicked: SevenSystem.rememberApps = !value
                    }
                }
                Note { text: "O Seven registra apenas os nomes dos aplicativos. Endereços e arquivos abertos ficam fora da lista." }
                Rule {}
                Setting {
                    title: SevenSystem.recentApps.length ? "Aplicativos recentes" : "Lista vazia"
                    Action {
                        text: "Limpar recentes"
                        enabled: SevenSystem.recentApps.length > 0
                        onClicked: SevenSystem.clearRecentApps()
                    }
                }
            }
            Panel {
                Setting {
                    title: SevenSystem.desktopUser
                    description: "Conta local"
                    icon: "user"
                    Action { text: "Abrir pasta"; onClicked: SevenSystem.launch("seven-files") }
                }
                Rule {}
                Fact { title: "Pasta pessoal"; value: SevenSystem.account }
                Note { text: "Os programas iniciados nesta sessão podem acessar seus arquivos. Use instaladores de fontes confiáveis." }
            }
            Panel {
                Setting {
                    icon: "seven-browser"
                    title: "Navegação privada"
                    description: "Seven Browser"
                    Action {
                        text: "Abrir janela"
                        enabled: SevenSystem.isInstalled("seven-browser")
                        onClicked: SevenSystem.openPrivateBrowser()
                    }
                }
                Note { text: "As páginas da janela privada ficam fora do histórico. Os arquivos baixados permanecem no computador." }
            }
        }
    }
    Component {
        id: guardView
        ColumnLayout {
            id: guardPage
            spacing: root.gap
            readonly property var info: SevenSystem.guard
            readonly property bool connected: info.mode !== undefined
            readonly property bool ready: connected && !info.locked && !SevenSystem.guardBusy
            property int section: 0
            readonly property bool advanced: section === 1
            readonly property var saved: info.profiles || ({})
            readonly property var inactive: Object.keys(saved).filter(key =>
                !(info.connections || []).some(item => item.uuid === key))
            readonly property bool automatic: info.mode === "auto"
            property int kind: 0
            onKindChanged: if (kind === 2) portDuration.seconds = 900
            property bool udp: false
            readonly property string draft: ["deny out", "deny in", "allow in"][kind] + (udp ? " udp " : " tcp ")
                + port.text + " " + (address.text.trim() || "*") + (device.text.trim() ? " " + device.text.trim() : "")
            function describe(entry) {
                let f = entry.split(" ")
                return (f[0] === "allow" ? "Permitir" : "Bloquear") + (f[1] === "out" ? " saída" : " entrada")
                    + "  ·  " + f[2].toUpperCase() + " " + f[3] + "  ·  " + (f[4] === "*" ? "Qualquer IP" : f[4])
                    + (f.length === 6 ? "  ·  " + f[5] : "")
            }
            function modeLabel(mode) {
                return ({ standard: "Padrão", web: "Web", offline: "Offline", auto: "Automático" })[mode] || ""
            }
            function deadline(key) {
                const limit = (info.temporary || {})[key]
                return limit ? "Expira em " + Qt.formatDateTime(new Date(limit.until * 1000), "dd/MM HH:mm:ss") : "Permanente"
            }
            function eventLabel(entry) {
                const names = { apply: "Política aplicada", mode: "Perfil alterado", profile: "Perfil da conexão alterado",
                    block: "Rede bloqueada", unblock: "Rede desbloqueada", rule: "Regra adicionada", remove: "Regra removida",
                    temporary: "Regra temporária", expire: "Prazo encerrado", links: "Proteção da conexão atualizada",
                    lock: "Bloqueio administrativo", unlock: "Edição liberada", failure: "Falha na aplicação",
                    "deny-user": "Saída bloqueada por UID", "unblock-user": "Bloqueio de UID removido", "import": "Política importada" }
                return names[entry.operation] || entry.operation
            }
            function eventValue(entry) {
                const value = entry.value
                if (entry.operation === "mode") return modeLabel(value)
                if (entry.operation === "temporary") {
                    const offset = value.indexOf(" ")
                    const rule = value.slice(offset + 1)
                    return value.slice(0, offset) + " s  ·  " + (rule.includes(" ") ? describe(rule) : rule)
                }
                if (value.startsWith("allow ") || value.startsWith("deny ")) return describe(value)
                return value
            }
            function submit(operation, value, seconds) {
                if (seconds === 0) SevenSystem.guardRequest(operation, value)
                else SevenSystem.guardRequest("temporary", seconds + " " + value)
            }
            component Duration: ColumnLayout {
                id: duration
                property int seconds: 0
                required property string subject
                spacing: 6
                Note { text: "Duração" }
                RowLayout {
                    Repeater {
                        model: [{ name: "15 min", time: 900 }, { name: "1 h", time: 3600 },
                                { name: "24 h", time: 86400 }, { name: "Sempre", time: 0 }]
                        delegate: Action {
                            required property var modelData
                            text: modelData.name
                            primary: modelData.time === duration.seconds
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: duration.subject + ", " + text
                            Accessible.checked: primary
                            onClicked: duration.seconds = modelData.time
                        }
                    }
                }
            }
            component Field: TextField {
                id: field
                Layout.fillWidth: true
                Layout.minimumWidth: 60
                implicitHeight: 36
                color: root.ink
                Accessible.name: placeholderText
                placeholderTextColor: root.muted
                font.pixelSize: 13
                maximumLength: 64
                validator: RegularExpressionValidator { regularExpression: /[^\s]*/ }
                background: Rectangle { color: root.sidebar; radius: 9; border.color: field.activeFocus ? root.activeInk : root.line }
            }
            Component.onCompleted: SevenSystem.guardRequest("status", "")
            Connections {
                target: root
                function onActiveFocusItemChanged() {
                    // Keep keyboard navigation visible even in small windows.
                    const item = root.activeFocusItem
                    if (!item) return
                    let ancestor = item.parent
                    while (ancestor && ancestor !== guardPage) ancestor = ancestor.parent
                    if (!ancestor) return
                    const y = item.mapToItem(guardPage, 0, 0).y
                    const scroll = content.contentItem
                    const bottom = y + item.height + 6
                    if (y < scroll.contentY) scroll.contentY = Math.max(0, y - 6)
                    else if (bottom > scroll.contentY + content.availableHeight)
                        scroll.contentY = Math.min(content.contentHeight - content.availableHeight, bottom - content.availableHeight)
                }
            }
            Timer {
                interval: 10000; repeat: true; running: root.visible && !SevenSystem.guardBusy
                onTriggered: SevenSystem.guardRequest("status", "")
            }
            Panel {
                Setting {
                    icon: "seven-guard"
                    title: !guardPage.connected ? (SevenSystem.guardBusy ? "Verificando proteção…" : "Estado indisponível") : guardPage.info.active
                           ? "Firewall ativo · IPv4 e IPv6" : "Proteção incompleta"
                    description: !guardPage.connected ? "Aguardando confirmação do sistema" : !guardPage.info.active
                        ? "As regras no kernel mudaram. Reaplique o perfil para restaurar a proteção."
                        : guardPage.modeLabel(guardPage.info.mode) + "  ·  " + guardPage.info.dropped + " pacotes descartados desde a última aplicação"
                    Action {
                        readonly property bool repair: guardPage.ready && !guardPage.info.active
                        text: repair ? "Restaurar" : "Atualizar"
                        enabled: !SevenSystem.guardBusy
                        onClicked: if (repair) SevenSystem.guardRequest("mode", guardPage.info.mode)
                                   else SevenSystem.guardRequest("status", "")
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    visible: !!guardPage.info.drops && !!guardPage.info.active
                    Repeater {
                        model: ["INPUT", "OUTPUT", "FORWARD"]
                        delegate: Rectangle {
                            id: counter
                            required property string modelData
                            required property int index
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            implicitHeight: 56
                            color: root.sidebar
                            radius: 10
                            Column {
                                anchors.centerIn: parent
                                spacing: 2
                                Caption {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    text: guardPage.info.drops ? guardPage.info.drops[counter.modelData] : "–"
                                    color: root.activeInk; font.pixelSize: 18; font.weight: Font.DemiBold
                                }
                                Caption {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    text: ["Entrada", "Saída", "Encaminhados"][counter.index]
                                    color: root.muted; font.pixelSize: 11
                                }
                            }
                        }
                    }
                }
                Note { visible: !!guardPage.info.locked; text: "Política gerenciada pelo administrador. Somente leitura." }
                Note {
                    visible: guardPage.info.monitoring === false
                    text: "Monitor indisponível. As permissões automáticas e os prazos estão suspensos. Verifique o serviço seven-guard-watch."
                    color: root.light ? "#a12644" : "#ffafa7"
                }
                Note { visible: text.length > 0; text: SevenSystem.guardError; color: root.light ? "#a12644" : "#ffafa7" }
            }
            RowLayout {
                spacing: root.narrow ? 3 : 6
                Repeater {
                    model: ["Proteção", "Regras", "Conexões", "Atividade"]
                    delegate: Action {
                        required property int index
                        required property string modelData
                        text: modelData
                        objectName: ["guardProtection", "guardRules", "guardConnections", "guardEvents"][index]
                        primary: guardPage.section === index
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: primary
                        onClicked: guardPage.section = index
                    }
                }
            }
            Panel {
                visible: guardPage.section === 0
                Heading { text: "Perfil de rede" }
                Repeater {
                    model: [
                        { key: "standard", name: "Padrão", detail: "Bloqueia conexões de entrada não solicitadas. Permite saídas e respostas." },
                        { key: "auto", name: "Automático", detail: "Usa Web nas redes desconhecidas. Escolha outros perfis por rede em Conexões." },
                        { key: "web", name: "Web", detail: "Limita saídas a portas de navegação, DNS, horário e configuração de rede. Bloqueia o encaminhamento." },
                        { key: "offline", name: "Offline", detail: "Interrompe o tráfego IP, inclusive conexões abertas. Mantém a comunicação local no computador." }
                    ]
                    delegate: Clickable {
                        id: profile
                        required property var modelData
                        objectName: "guard-" + modelData.key
                        readonly property bool chosen: guardPage.connected && guardPage.info.mode === modelData.key
                        Layout.fillWidth: true
                        implicitHeight: profileRow.implicitHeight + 18
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.name + ". " + modelData.detail
                        Accessible.checked: chosen
                        enabled: guardPage.ready
                        onClicked: if (!chosen || !guardPage.info.active) SevenSystem.guardRequest("mode", modelData.key)
                        background: Rectangle {
                            radius: 11
                            color: profile.chosen ? root.selected : profile.hovered ? root.hover : "transparent"
                            border.color: profile.visualFocus ? root.ink : profile.chosen ? root.activeInk : root.line
                        }
                        RowLayout {
                            id: profileRow
                            x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 24
                            spacing: 12
                            Rectangle {
                                width: 18; height: 18; radius: 9
                                color: "transparent"; border.color: profile.chosen ? root.activeInk : root.muted
                                Rectangle { anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.activeInk; visible: profile.chosen }
                            }
                            ColumnLayout {
                                spacing: 2
                                Caption { text: profile.modelData.name; font.weight: Font.DemiBold }
                                Note { text: profile.modelData.detail }
                            }
                        }
                    }
                }
            }
            Panel {
                visible: guardPage.advanced
                Heading { text: "Regra por porta" }
                Note { text: "Saída usa a porta de destino. Entrada usa a porta local. Bloqueios têm prioridade sobre permissões." }
                RowLayout {
                    Action { text: "Saída"; primary: guardPage.kind === 0; onClicked: guardPage.kind = 0 }
                    Action { text: "Entrada"; primary: guardPage.kind !== 0; onClicked: guardPage.kind = 1 }
                    Item { Layout.fillWidth: true }
                    Action { text: "TCP"; primary: !guardPage.udp; onClicked: guardPage.udp = false }
                    Action { text: "UDP"; primary: guardPage.udp; onClicked: guardPage.udp = true }
                }
                Setting {
                    visible: guardPage.kind !== 0
                    title: "Permitir esta entrada"
                    description: "Apenas em conexões com o perfil Padrão. Informe a origem que poderá acessar o serviço."
                    Toggle {
                        value: guardPage.kind === 2
                        Accessible.name: "Permitir esta entrada"
                        onClicked: guardPage.kind = value ? 1 : 2
                    }
                }
                Duration { id: portDuration; subject: "Regra por porta" }
                Note {
                    visible: guardPage.kind === 2
                    text: portDuration.seconds ? "Ao vencer, a regra deixa de aceitar novas conexões. Conexões já abertas podem continuar."
                        : "Esta permissão ficará salva até você removê-la."
                }
                RowLayout {
                    Field { id: port; objectName: "guardPort"; placeholderText: "Porta"; maximumLength: 5
                        Layout.maximumWidth: 86; validator: IntValidator { bottom: 1; top: 65535 } }
                    Field { id: address; objectName: "guardAddress"; placeholderText: guardPage.kind === 2 ? "Origem IP ou CIDR" : "IP ou CIDR (todos)" }
                }
                RowLayout {
                    Field { id: device; placeholderText: "Interface (todas)"; maximumLength: 15 }
                    Action {
                        objectName: "guardAdd"
                        text: guardPage.kind === 2 ? "Permitir" : "Bloquear"
                        primary: true
                        enabled: guardPage.ready && port.acceptableInput && (guardPage.kind !== 2 || address.text.trim() !== "")
                        onClicked: guardPage.submit("rule", guardPage.draft, portDuration.seconds)
                    }
                }
            }
            Panel {
                visible: guardPage.advanced
                Heading { text: "Regras salvas" }
                Note { visible: !(guardPage.info.rules || []).length; text: "Nenhuma regra de porta adicionada." }
                Repeater {
                    model: guardPage.info.rules || []
                    delegate: Setting {
                        id: rule
                        required property string modelData
                        title: guardPage.describe(modelData)
                        description: guardPage.deadline(modelData) + "  ·  " + (!guardPage.info.active ? "Estado indisponível"
                            : guardPage.info.enabled && !guardPage.info.enabled.includes(modelData)
                            ? "Suspensa neste perfil" : guardPage.info.hits[modelData] + " pacotes desde a aplicação")
                        Action {
                            text: "Remover"; enabled: guardPage.ready
                            Accessible.name: "Remover " + rule.title
                            onClicked: SevenSystem.guardRequest("remove", rule.modelData)
                        }
                    }
                }
            }
            Panel {
                visible: guardPage.advanced
                Heading { text: "Bloquear endereço ou rede" }
                Note { text: "A regra vale nos dois sentidos e também para conexões abertas. Uma rede pode incluir vários sites." }
                Duration { id: ipDuration; subject: "Bloqueio de rede" }
                RowLayout {
                    Layout.fillWidth: true
                    Field {
                        id: ip
                        objectName: "guardIp"
                        placeholderText: "IP ou rede CIDR"
                        onAccepted: if (blockButton.enabled) blockButton.click()
                    }
                    Action {
                        id: blockButton
                        text: "Bloquear"; primary: true
                        enabled: guardPage.ready && ip.text.trim().length > 0
                        onClicked: guardPage.submit("block", ip.text.trim(), ipDuration.seconds)
                    }
                }
                Repeater {
                    model: guardPage.info.blocked || []
                    delegate: Setting {
                        id: block
                        required property string modelData
                        title: modelData
                        description: guardPage.deadline(modelData)
                        Action {
                            text: "Remover"; enabled: guardPage.ready
                            Accessible.name: "Remover " + block.modelData
                            onClicked: SevenSystem.guardRequest("unblock", block.modelData)
                        }
                    }
                }
            }
            Panel {
                visible: guardPage.advanced
                Heading { text: "Saída por conta de serviço" }
                Note {
                    text: "O administrador pode bloquear a saída IP de um aplicativo com conta exclusiva usando seven-guard deny-user UID. O bloqueio vale para toda a conta."
                }
                Note { visible: !(guardPage.info.denied_uids || []).length; text: "Nenhuma conta bloqueada." }
                Repeater {
                    model: guardPage.info.denied_uids || []
                    delegate: Fact {
                        required property int modelData
                        title: "UID " + modelData
                        value: "Saída bloqueada"
                    }
                }
            }
            Panel {
                visible: guardPage.section === 2
                Heading { text: "Perfis por conexão" }
                Note {
                    text: "O modo Automático usa Web nas interfaces sem perfil. Selecione Padrão apenas para redes confiáveis. O perfil acompanha a conexão salva no NetworkManager."
                }
                Action {
                    visible: !guardPage.automatic
                    text: "Ativar Automático"
                    objectName: "guardEnableAuto"
                    enabled: guardPage.ready
                    primary: true
                    onClicked: SevenSystem.guardRequest("mode", "auto")
                }
                Note {
                    visible: !(guardPage.info.connections || []).length
                    text: guardPage.info.networkAvailable ? "Sem conexões gerenciadas ativas."
                        : "Não foi possível consultar o NetworkManager. Redes sem identificação usam Web no modo Automático."
                }
                Repeater {
                    model: guardPage.info.connections || []
                    delegate: ColumnLayout {
                        id: connection
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 8
                        Rule {}
                        Setting {
                            title: connection.modelData.name + "  ·  " + connection.modelData.device
                            description: connection.modelData.uuid
                        }
                        RowLayout {
                            Repeater {
                                model: ["web", "standard", "offline"]
                                delegate: Action {
                                    required property string modelData
                                    text: guardPage.modeLabel(modelData)
                                    primary: (guardPage.saved[connection.modelData.uuid] || "web") === modelData
                                    enabled: guardPage.ready && guardPage.automatic
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: connection.modelData.name + ", " + text
                                    Accessible.checked: primary
                                    onClicked: SevenSystem.guardRequest("profile", connection.modelData.uuid + " " + modelData)
                                }
                            }
                        }
                    }
                }
                Note { text: "Web suspende permissões de entrada. Offline também interrompe conexões abertas nessa interface e pode impedir a renovação do endereço IP." }
            }
            Panel {
                visible: guardPage.section === 2 && guardPage.inactive.length > 0
                Heading { text: "Outros perfis salvos" }
                Repeater {
                    model: guardPage.inactive
                    delegate: Setting {
                        id: stored
                        required property string modelData
                        title: guardPage.modeLabel(guardPage.saved[modelData])
                        description: modelData
                        Action {
                            text: "Remover"
                            enabled: guardPage.ready
                            Accessible.name: "Remover perfil " + stored.modelData
                            onClicked: SevenSystem.guardRequest("profile", stored.modelData + " web")
                        }
                    }
                }
            }
            Panel {
                visible: guardPage.section === 3
                Heading { text: "Atividade recente" }
                Note { text: "Até 64 alterações de política neste computador. O histórico não inclui páginas acessadas nem o conteúdo dos pacotes." }
                Note { visible: !(guardPage.info.events || []).length; text: "Nenhuma alteração registrada." }
                Repeater {
                    model: guardPage.info.events || []
                    delegate: ColumnLayout {
                        id: logEntry
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 5
                        Rule {}
                        Note {
                            text: Qt.formatDateTime(new Date(logEntry.modelData.time * 1000), "dd/MM/yyyy  HH:mm:ss")
                                + "  ·  UID " + logEntry.modelData.uid
                        }
                        Setting { title: guardPage.eventLabel(logEntry.modelData); description: guardPage.eventValue(logEntry.modelData) }
                    }
                }
            }
            Panel {
                visible: guardPage.section === 0
                Setting {
                    icon: "seven-browser"; title: "Seven Guard no navegador"
                    description: "Use o escudo ao lado do endereço ou Ctrl + Shift + G para gerenciar rastreadores, domínios e HTTPS."
                    Action { text: "Abrir"; onClicked: SevenSystem.openBrowser("", true) }
                }
            }
            Panel {
                visible: guardPage.section === 0
                Heading { text: "Abrir sem rede" }
                Note { text: "Isole a rede IP de um novo aplicativo e dos seus processos. Arquivos e serviços locais continuam acessíveis." }
                RowLayout {
                    Action { text: "Terminal"; onClicked: failed.visible = !SevenSystem.launchOffline("seven-terminal") }
                    Action { text: "Navegador privado"; onClicked: failed.visible = !SevenSystem.launchOffline("seven-browser") }
                }
                Note { id: failed; visible: false; text: "Não foi possível iniciar o aplicativo." }
            }
        }
    }
    Component {
        id: updatesView
        ColumnLayout {
            spacing: root.gap
            Panel {
                Setting {
                    title: "Atualização do sistema"
                    icon: "download"
                    description: "Esta imagem não tem um repositório de atualizações configurado."
                }
                Rule {}
                Fact { title: "Sistema instalado"; value: SevenSystem.osName }
                Fact { title: "Kernel"; value: SevenSystem.kernel }
            }
            Link {
                text: "Sobre este computador"
                description: "Ver detalhes da instalação atual."
                iconName: "info"
                onClicked: root.selectPage(8)
            }
        }
    }
    Component {
        id: aboutView
        ColumnLayout {
            spacing: root.gap
            Panel {
                RowLayout {
                    spacing: root.pad
                    Glyph { name: "seven"; size: 48 }
                    ColumnLayout {
                        Heading { text: SevenSystem.osName }
                        Note { text: "Seven Desktop" }
                    }
                }
                Rule {}
                Fact { title: "Computador"; value: root.computer }
                Fact { title: "Arquitetura"; value: SevenSystem.architecture }
                Fact { title: "Kernel"; value: SevenSystem.kernel }
                Fact { title: "Tempo ligado"; value: SevenSystem.uptime || "Indisponível" }
            }
            Link {
                text: "Atualizações"
                iconName: "download"
                description: "Ver a configuração de atualização."
                onClicked: root.selectPage(7)
            }
        }
    }

    Dialog {
        id: power
        property bool restart: false
        function ask(reboot) {
            restart = reboot
            error.text = ""
            open()
        }
        modal: true
        anchors.centerIn: parent
        width: Math.min(370, root.width - 40)
        padding: 22
        background: Rectangle { radius: 16; color: root.card; border.color: root.line }
        contentItem: ColumnLayout {
            spacing: 16
            Heading { text: power.restart ? "Reiniciar o computador?" : "Desligar o computador?" }
            Note { text: "Salve seus arquivos antes de continuar." }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 9
                Action { text: "Cancelar"; onClicked: power.reject() }
                Action { text: power.restart ? "Reiniciar" : "Desligar"; primary: true; onClicked: power.accept() }
            }
        }
        onAccepted: restart ? SevenSystem.reboot() : SevenSystem.powerOff()
    }

    Connections {
        target: SevenSystem
        function onOperationFailed(message) { error.text = message }
    }
}
