import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    title: "Jogos"
    visible: true
    width: 920; height: 590
    minimumWidth: 560; minimumHeight: 360
    readonly property bool light: SevenSystem.lightTheme
    readonly property color ink: light ? "#12213a" : "#f4f7ff"
    readonly property color secondary: light ? "#455973" : "#b6c5e0"
    readonly property color surface: light ? "white" : "#192640"
    readonly property color accent: SevenSystem.accent
    readonly property bool busy: ["prepare", "launch"].includes(Steam.state)
    property bool restoreAfterSession: false
    property string actionError: ""
    readonly property bool compact: height < 475 || width < 680
    readonly property int gap: compact ? 12 : 22
    color: light ? "#eff4fc" : "#0f172b"
    Component.onCompleted: Steam.refresh()
    // Keep the helper alive while the service or the client is running.
    onClosing: close => {
        if (busy) {
            root.restoreAfterSession = true
            close.accepted = false
            showMinimized()
        }
    }
    Timer { id: clearError; interval: 12000; onTriggered: root.actionError = "" }
    Connections {
        target: Steam
        property string previousState: ""
        function onChanged() {
            const previous = previousState
            previousState = Steam.state
            if (root.busy || Steam.state === "ready") root.actionError = ""
            if (Steam.state === "error" && (previous === "prepare" || previous === "launch")) {
                root.actionError = previous === "prepare" ? Steam.message : "Não foi possível abrir a Steam."
                clearError.restart()
            }
            if (Steam.state === "ready") confirm.close()
            if (!root.busy && root.restoreAfterSession) {
                root.restoreAfterSession = false
                if (root.visibility === Window.Minimized) root.showNormal()
            }
        }
    }
    component LabelText: Text {
        color: root.ink
        font.pixelSize: 15
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
    }
    component Action: AbstractButton {
        id: btn
        property bool primary: false
        implicitWidth: label.implicitWidth + 34
        implicitHeight: root.compact ? 36 : 42
        hoverEnabled: true
        Keys.onReturnPressed: clicked()
        background: Rectangle {
            radius: 12
            color: btn.primary ? Qt.lighter(root.accent, btn.hovered ? 1.12 : 1)
                 : Qt.alpha(root.ink, btn.hovered ? 0.14 : 0.07)
            border.color: btn.visualFocus ? root.ink : "transparent"
            opacity: !btn.enabled ? 0.6 : btn.down ? 0.78 : 1
        }
        contentItem: LabelText {
            id: label
            text: btn.text
            color: btn.primary ? "#071932" : root.ink
            font.weight: Font.DemiBold
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }
    Flickable {
        id: scroll
        anchors.fill: parent
        contentWidth: width
        contentHeight: layout.implicitHeight + 2 * root.gap
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        ColumnLayout {
            id: layout
            x: root.gap; y: x; width: scroll.width - 2 * x
            spacing: root.gap
            RowLayout {
                spacing: 12
                Image {
                    source: "qrc:/seven/icons/seven-games.svg"
                    sourceSize: Qt.size(112,112)
                    Layout.preferredWidth: root.compact ? 32 : 44
                    Layout.preferredHeight: Layout.preferredWidth
                }
                LabelText {
                    text: "Jogos"
                    font.pixelSize: root.compact ? 22 : 29
                    font.weight: Font.DemiBold
                    Layout.fillWidth: true
                }
                Action {
                    text: "Controles"
                    Accessible.description: "Conectar um controle por Bluetooth ou USB"
                    onClicked: {
                        if (!SevenSystem.openGamepads()) {
                            root.actionError = "Não foi possível abrir os controles."
                            clearError.restart()
                        }
                    }
                }
                Action { text: root.compact ? "Monitor" : "Monitor do Sistema"; onClicked: SevenSystem.launch("seven-monitor") }
            }
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: root.compact ? 126 : Math.min(248, root.height * 0.37)
                clip: true
                Image {
                    anchors.fill: parent
                    fillMode: Image.PreserveAspectCrop
                    source: "qrc:/seven/wallpapers/aura.jpg"
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: "#f5081233" }
                        GradientStop { position: 0.53; color: "#ba0d1840" }
                        GradientStop { position: 1; color: "#10132a52" }
                    }
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    x: root.compact ? 20 : 34
                    spacing: root.compact ? 2 : 7
                    LabelText {
                        text: "BIBLIOTECA DE JOGOS"
                        color: "#89f3eb"
                        font.pixelSize: 12; font.letterSpacing: 2
                        font.weight: Font.Bold
                    }
                    LabelText {
                        text: "Steam"
                        font.pixelSize: root.compact ? 36 : 54
                        font.weight: Font.Bold; font.letterSpacing: -1
                        color: "white"
                    }
                    LabelText {
                        text: "Jogos para Linux e títulos compatíveis com Proton"
                        color: "#e2edff"; font.pixelSize: root.compact ? 14 : 16
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: statusRow.implicitHeight + 2 * root.gap
                color: root.surface; radius: 18
                border.color: Qt.alpha(root.ink, 0.08)
                RowLayout {
                    id: statusRow
                    x: root.gap; y: x; width: parent.width - 2 * x; spacing: 18
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 5
                        LabelText {
                            text: Steam.state === "ready" ? "Tudo pronto" : Steam.state === "launch" ? "Steam aberta"
                                : Steam.state === "prepare" ? "Preparando a Steam" : "Primeiro acesso"
                            font.pixelSize: 18; font.weight: Font.DemiBold
                        }
                        LabelText {
                            Layout.fillWidth: true
                            text: root.actionError || (root.busy || Steam.state === "ready"
                                ? Steam.message : "Instale a Steam para acessar sua biblioteca de jogos.")
                            color: root.actionError ? (root.light ? "#8a4512" : "#ffcb89") : root.secondary
                        }
                    }
                    Action {
                        id: primary
                        objectName: "steamAction"
                        primary: true
                        enabled: !root.busy && Steam.state !== "status"
                        text: Steam.state === "ready" ? "Abrir Steam"
                            : root.busy ? "Em andamento" : "Instalar Steam"
                        onClicked: {
                            if (Steam.state === "ready") Steam.launch()
                            else confirm.open()
                        }
                    }
                }
            }
            RowLayout {
                spacing: 16
                LabelText {
                    text: "Para usar o Proton, abra as propriedades do jogo na Steam e escolha Compatibilidade."
                    color: root.secondary; Layout.fillWidth: true
                }
                Action {
                    text: "ProtonDB"
                    objectName: "protonLookup"
                    Accessible.description: "Pesquisar a compatibilidade de um jogo"
                    onClicked: compatibility.open()
                }
                Action {
                    text: root.compact ? "Suporte" : "Suporte da Steam"
                    onClicked: SevenSystem.openBrowser("https://help.steampowered.com/pt-br/", false)
                }
            }
            LabelText {
                id: error
                visible: !!text; color: root.secondary; Layout.fillWidth: true
                Connections { target: SevenSystem; function onOperationFailed(reason) { error.text = reason } }
            }
        }
    }
    Popup {
        id: compatibility
        objectName: "compatibility"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true; focus: true
        padding: root.compact ? 16 : 24
        width: Math.min(500, root.width - 32)
        onOpened: gameQuery.forceActiveFocus()
        onClosed: gameQuery.clear()
        readonly property string query: gameQuery.text.trim()
        readonly property string address: !query ? ""
            : "https://www.protondb.com/" + (/^[1-9][0-9]{0,9}$/.test(query)
                ? "app/" + query : "search?q=" + encodeURIComponent(query))
        function lookup() {
            if (!address) return
            if (SevenSystem.openBrowser(address, false)) close()
        }
        background: Rectangle {
            color: root.surface; radius: 18
            border.color: Qt.alpha(root.ink, 0.18)
        }
        contentItem: ColumnLayout {
            spacing: root.compact ? 10 : 16
            LabelText { text: "Compatibilidade dos jogos"; font.pixelSize: 21; font.bold: true }
            LabelText {
                Layout.fillWidth: true; color: root.secondary
                text: "Consulte relatos sobre desempenho, controles e versões do Proton. O Seven Browser abre a busca no ProtonDB."
            }
            TextField {
                id: gameQuery
                objectName: "gameQuery"
                Layout.fillWidth: true
                color: root.ink; font.pixelSize: 16
                padding: 12; selectByMouse: true
                maximumLength: 140
                placeholderText: "Nome do jogo ou ID da Steam"
                placeholderTextColor: root.secondary
                Accessible.name: placeholderText
                onAccepted: compatibility.lookup()
                background: Rectangle {
                    color: Qt.alpha(root.ink, 0.06)
                    radius: 10; border.color: gameQuery.activeFocus ? root.accent : Qt.alpha(root.ink, 0.18)
                }
            }
            LabelText {
                Layout.fillWidth: true; color: root.secondary; font.pixelSize: 13
                text: "Conecte o controle antes de abrir a Steam. Alguns jogos online precisam que o estúdio habilite o suporte ao Proton."
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Action { text: "Fechar"; onClicked: compatibility.close() }
                Action {
                    objectName: "protonSearch"
                    text: "Pesquisar"; primary: true
                    enabled: !!compatibility.address
                    onClicked: compatibility.lookup()
                }
            }
        }
    }
    Popup {
        id: confirm
        objectName: "steamConfirm"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true; focus: true
        width: Math.min(490, root.width - 32); padding: 24
        background: Rectangle { color: root.surface; radius: 18; border.color: Qt.alpha(root.ink, 0.18) }
        contentItem: ColumnLayout {
            spacing: 15
            LabelText { text: "Instalar a Steam?"; font.pixelSize: 21; font.bold: true }
            LabelText {
                Layout.fillWidth: true
                text: "O Seven vai baixar o instalador oficial da Valve e as bibliotecas para jogos de 32 e 64 bits."
            }
            LabelText {
                Layout.fillWidth: true
                visible: Steam.state === "error"
                text: Steam.message
                color: root.light ? "#8a4512" : "#ffcb89"
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Action { text: "Cancelar"; onClicked: confirm.close() }
                Action {
                    text: "Baixar e instalar"; primary: true
                    enabled: Steam.state === "install"
                    objectName: "steamPrepare"
                    onClicked: { confirm.close(); Steam.prepare() }
                }
            }
        }
    }
}
