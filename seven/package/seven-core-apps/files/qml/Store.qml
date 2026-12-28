import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs

Window {
    id: root
    width: 860
    height: 636
    minimumWidth: 590
    minimumHeight: 380
    visible: true
    title: "Seven Store"
    color: light ? "#f7f9fc" : "#0f172b"

    readonly property bool light: SevenSystem.lightTheme
    readonly property color accent: SevenSystem.accent
    readonly property color ink: light ? "#172338" : "#f4f7ff"
    readonly property color muted: light ? "#51627b" : "#b6c5e0"
    readonly property color line: light ? "#d9e1ed" : "#324467"
    readonly property color surface: light ? "#ffffff" : "#192640"
    readonly property bool compact: width < 690 || height < 510
    readonly property int margin: compact ? 14 : 22
    readonly property var catalog: [
        { title: "Seven Browser", description: "Navegue na web e organize seus favoritos.", command: "seven-browser" },
        { title: "Seven Mail", description: "Leia e escreva e-mails ou abra arquivos .eml.", command: "seven-mail" },
        { title: "Jogos", description: "Prepare a Steam e acesse sua biblioteca de jogos.", command: "seven-games" },
        { title: "Seven Android", description: "Abra APKs em janelas do Seven OS.", command: "seven-android" },
        { title: "Arquivos", description: "Encontre pastas e abra arquivos e programas.", command: "seven-files" },
        { title: "Configurações", description: "Personalize o sistema, o som e a rede Wi-Fi.", command: "seven-settings" },
        { title: "Terminal", description: "Execute comandos e scripts.", command: "seven-terminal" },
        { title: "Monitor do Sistema", description: "Acompanhe o uso de CPU, memória e disco.", command: "seven-monitor" }
    ]

    function normalize(value) {
        return value.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    }
    function notify(message) {
        notice.text = message
        dismiss.restart()
    }
    function launch(app) {
        if (app && SevenSystem.launch(app.command)) notify("Abrindo " + app.title + "…")
    }
    function openCurrent() {
        if (!apps.currentItem) return
        if (apps.currentItem.installed) launch(apps.currentItem.modelData)
        else notify("Aplicativo não instalado.")
    }
    function selectInstaller() {
        dismiss.stop()
        installer.open()
    }
    function focusSearch() {
        search.forceActiveFocus()
        search.selectAll()
    }

    Shortcut { sequence: "Ctrl+F"; enabled: !confirm.visible && !installer.visible; onActivated: root.focusSearch() }
    Shortcut {
        sequence: "Ctrl+O"
        enabled: SevenSystem.wineInstalled && !confirm.visible && !installer.visible
        onActivated: root.selectInstaller()
    }

    component Caption: Text {
        color: root.ink
        font.family: "Cantarell"
        font.pixelSize: 14
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component ActionButton: AbstractButton {
        id: action
        property bool primary: false
        implicitWidth: Math.max(90, label.implicitWidth + 30)
        implicitHeight: 35
        hoverEnabled: true
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            radius: 9
            color: !action.enabled ? "transparent"
                : action.primary ? (action.down ? Qt.darker(root.accent, 1.12)
                    : action.hovered ? Qt.lighter(root.accent, 1.1) : root.accent)
                : Qt.alpha(root.accent, action.down ? 0.34 : action.hovered ? 0.26 : 0.13)
            border.color: action.visualFocus ? root.ink : action.enabled && !action.primary ? Qt.alpha(root.accent, 0.42) : "transparent"
            border.width: action.visualFocus ? 2 : 1
        }
        contentItem: Caption {
            id: label
            text: action.text
            font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter
            color: action.enabled ? (action.primary ? "#0a1122" : root.light ? root.ink : root.accent) : root.muted
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.margin
        spacing: root.compact ? 9 : 14
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Image {
                source: "qrc:/seven/icons/seven-store.svg"
                sourceSize: Qt.size(96, 96)
                Layout.preferredWidth: root.compact ? 36 : 44
                Layout.preferredHeight: Layout.preferredWidth
            }
            Caption {
                Layout.fillWidth: true
                text: root.title
                font.pixelSize: root.compact ? 21 : 25
                font.bold: true
            }
            TextField {
                id: search
                Layout.preferredWidth: Math.min(root.width * 0.45, 355)
                Layout.preferredHeight: 39
                leftPadding: 40
                rightPadding: 34
                focus: true
                placeholderText: "Pesquisar aplicativos"
                Accessible.name: placeholderText
                selectByMouse: true
                color: root.ink
                selectionColor: root.accent
                selectedTextColor: "#0a1122"
                placeholderTextColor: root.muted
                font.family: "Cantarell"
                font.pixelSize: 14
                background: Rectangle {
                    color: root.surface
                    border.color: search.activeFocus ? root.accent : root.line
                    radius: 11
                }
                Image {
                    anchors.left: parent.left
                    anchors.leftMargin: 13
                    anchors.verticalCenter: parent.verticalCenter
                    source: "qrc:/seven/icons/search" + (root.light ? "-dark" : "") + ".svg"
                    sourceSize: Qt.size(40, 40)
                    width: 18; height: 18
                }
                AbstractButton {
                    visible: search.text.length > 0
                    text: "Limpar pesquisa"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 32; height: 32
                    padding: 8
                    contentItem: Image {
                        source: "qrc:/seven/icons/close" + (root.light ? "-dark" : "") + ".svg"
                        sourceSize: Qt.size(32, 32)
                    }
                    onClicked: { search.clear(); root.focusSearch() }
                }
                onAccepted: root.openCurrent()
                Keys.onDownPressed: if (apps.count) apps.forceActiveFocus(Qt.TabFocusReason)
                Keys.onEscapePressed: clear()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: root.compact ? 2 : 6
            Caption {
                Layout.fillWidth: true
                text: search.text.trim() ? "Resultados da busca" : "Aplicativos do sistema"
                font.pixelSize: root.compact ? 16 : 18
                font.bold: true
            }
            Caption {
                text: apps.count === 1 ? "1 aplicativo" : apps.count + " aplicativos"
                font.pixelSize: 13
                color: root.muted
            }
        }

        ListView {
            id: apps
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: height < 240 ? 3 : root.compact ? 4 : 7
            readonly property int rowHeight: Math.max(28,
                Math.min(90, Math.floor((height - spacing * (root.catalog.length - 1)) / root.catalog.length)))
            readonly property string query: root.normalize(search.text)
            model: root.catalog.filter(app => root.normalize(app.title + " " + app.description).includes(query))
            onModelChanged: currentIndex = count > 0 ? 0 : -1
            ScrollBar.vertical: ScrollBar {}
            Keys.onReturnPressed: root.openCurrent()
            Keys.onEnterPressed: root.openCurrent()
            Keys.onEscapePressed: { search.clear(); root.focusSearch() }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Up && currentIndex === 0) {
                    root.focusSearch()
                    event.accepted = true
                }
            }
            delegate: Rectangle {
                id: appRow
                required property var modelData
                required property int index
                readonly property bool installed: SevenSystem.isInstalled(modelData.command)
                readonly property bool selected: ListView.isCurrentItem && apps.activeFocus
                width: apps.width - (apps.contentHeight > apps.height ? 12 : 0)
                height: apps.rowHeight
                radius: 12
                color: hover.hovered || selected ? Qt.tint(root.surface, Qt.alpha(root.accent, 0.07)) : root.surface
                border.color: selected ? root.accent : root.line
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.title + ". " + modelData.description
                HoverHandler { id: hover }
                ToolTip.visible: hover.hovered && apps.rowHeight < 54
                ToolTip.delay: 600
                ToolTip.text: modelData.description
                TapHandler {
                    onTapped: {
                        apps.currentIndex = appRow.index
                        apps.forceActiveFocus(Qt.MouseFocusReason)
                    }
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: root.compact ? 11 : 16
                    anchors.rightMargin: anchors.leftMargin
                    spacing: root.compact ? 12 : 16
                    Image {
                        source: "qrc:/seven/icons/" + appRow.modelData.command + ".svg"
                        sourceSize: Qt.size(104, 104)
                        Layout.preferredWidth: Math.min(50, Math.floor(appRow.height * 0.63))
                        Layout.preferredHeight: Layout.preferredWidth
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Caption {
                            Layout.fillWidth: true
                            text: appRow.modelData.title
                            font.pixelSize: root.compact ? 15 : 16
                            font.bold: true
                        }
                        Caption {
                            Layout.fillWidth: true
                            visible: apps.rowHeight >= 54
                            text: appRow.modelData.description
                            color: root.muted
                            font.pixelSize: 13
                        }
                    }
                    ActionButton {
                        Layout.preferredHeight: Math.min(35, apps.rowHeight - 6)
                        enabled: appRow.installed
                        text: enabled ? "Abrir" : "Ausente"
                        Accessible.name: enabled ? "Abrir " + appRow.modelData.title : appRow.modelData.title + " não instalado"
                        onClicked: root.launch(appRow.modelData)
                    }
                }
            }

            Column {
                anchors.centerIn: parent
                visible: apps.count === 0
                spacing: 7
                Caption {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "Nenhum aplicativo encontrado"
                    font.pixelSize: 17
                    font.bold: true
                }
                Caption {
                    text: "Tente outro termo ou limpe a pesquisa."
                    color: root.muted
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: root.compact ? 76 : 101
            radius: 15
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: root.light ? "#e2edff" : "#1b3754" }
                GradientStop { position: 1; color: root.light ? "#e5f5f3" : "#14313d" }
            }
            border.color: root.light ? "#c0d9ed" : "#28506b"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: root.compact ? 12 : 18
                anchors.rightMargin: anchors.leftMargin
                spacing: root.compact ? 12 : 16
                Rectangle {
                    Layout.preferredWidth: root.compact ? 40 : 54
                    Layout.preferredHeight: Layout.preferredWidth
                    radius: root.compact ? 12 : 16
                    color: "#2964ba"
                    Image {
                        anchors.centerIn: parent
                        width: parent.width * 0.64
                        height: width
                        source: "qrc:/seven/icons/windows.svg"
                        sourceSize: Qt.size(72, 72)
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 3
                    Caption { text: "Aplicativos do Windows"; font.pixelSize: root.compact ? 15 : 17; font.bold: true }
                    Caption {
                        Layout.fillWidth: true
                        text: SevenSystem.wineInstalled
                            ? "Abra um instalador .exe ou .msi com o Wine. A compatibilidade varia por programa."
                            : "O Wine ou o instalador local não está disponível nesta imagem."
                        wrapMode: Text.Wrap
                        color: root.muted
                        font.pixelSize: 13
                    }
                }
                ActionButton {
                    text: "Escolher instalador"
                    enabled: SevenSystem.wineInstalled
                    primary: true
                    ToolTip.visible: hovered
                    ToolTip.text: "Selecionar arquivo local    ·    Ctrl+O"
                    ToolTip.delay: 600
                    onClicked: root.selectInstaller()
                }
            }
        }
    }

    Dialogs.FileDialog {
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

    Connections {
        target: SevenSystem
        function onOperationFailed(message) { root.notify(message) }
    }

    Rectangle {
        visible: dismiss.running
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.margin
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
    Timer { id: dismiss; interval: 4500 }
}
