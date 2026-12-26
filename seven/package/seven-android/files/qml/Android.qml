pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs
import Seven.Android 1.0

Window {
    id: root
    width: 826
    height: 650
    minimumWidth: 490
    minimumHeight: 370
    title: "Seven Android"
    visible: true
    color: "#0b1320"
    readonly property color ink: "#f4f8ff"
    readonly property color muted: "#b1c0d6"
    readonly property color accent: "#61dfbd"
    readonly property bool review: Phone.state === "review"
    readonly property bool busy: Phone.state === "busy"
    readonly property bool error: Phone.state === "error"
    readonly property bool compact: height < 550
    readonly property bool device: Phone.running && !review && !busy && !error
    property bool confirming: false
    property bool closeWhenOff: false
    property string toast
    function note(message) { toast = message; disappear.restart() }
    onClosing: event => {
        if (Phone.running) {
            event.accepted = false
            if (Phone.state !== "closing") confirming = true
        }
    }
    Connections {
        target: Phone
        function onNotify(text) { root.note(text) }
        function onChanged() {
            if (!Phone.running && root.closeWhenOff) root.close()
            if (Phone.state === "active") {
                root.closeWhenOff = false
                phoneScreen.forceActiveFocus()
            }
        }
    }
    Dialogs.FileDialog {
        id: picker
        property bool iso: false
        title: iso ? "Imagem do Bliss OS 16.9.7 FOSS" : "Abrir aplicativo Android"
        nameFilters: iso ? ["Imagem Android (*.iso *.ISO)"] : ["Pacote Android (*.apk *.APK)", "Todos os arquivos (*)"]
        onAccepted: if (iso) Phone.importImage(selectedFile); else Phone.review(selectedFile)
        function choose(image) { iso = image; open() }
    }
    Dialogs.FolderDialog {
        id: location
        title: "Escolha onde guardar o Android e seus aplicativos"
        onAccepted: Phone.selectStorage(selectedFolder)
    }
    component LabelText: Text {
        color: root.ink
        font.pixelSize: 15
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        lineHeight: 1.08
    }
    component Action: AbstractButton {
        id: button
        property bool primary: false
        property bool destructive: false
        property string glyph
        property string tip
        implicitHeight: root.compact ? 36 : 42
        implicitWidth: glyph ? 42 : label.implicitWidth + 32
        hoverEnabled: true
        ToolTip.visible: hovered && !!tip
        ToolTip.text: tip
        ToolTip.delay: 600
        Accessible.name: tip || text
        opacity: enabled ? 1 : 0.45
        background: Rectangle {
            radius: 12
            color: button.primary ? (button.hovered ? "#92f7d8" : root.accent)
                 : button.down ? "#344764" : button.hovered ? "#263854" : "#1a293f"
            border.color: button.visualFocus ? root.ink : button.primary ? "transparent" : "#334661"
        }
        contentItem: Item {
            LabelText {
                id: label
                anchors.centerIn: parent
                text: button.text
                font.pixelSize: 14
                font.weight: Font.DemiBold
                color: button.primary ? "#09281f" : button.destructive ? "#ff9a9b" : root.ink
            }
            Image {
                anchors.centerIn: parent
                width: 19; height: width; sourceSize: Qt.size(48,48)
                source: button.glyph ? "qrc:/seven/icons/" + button.glyph + ".svg" : ""
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: !root.device
        gradient: Gradient {
            GradientStop { position: 0; color: "#122b39" }
            GradientStop { position: 0.55; color: "#101b2b" }
            GradientStop { position: 1; color: "#0b1320" }
        }
        Flickable {
            anchors.fill: parent
            contentHeight: Math.max(height, center.height + 40)
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollBar.vertical: ScrollBar {}
            Column {
                id: center
                x: Math.round((parent.width - width) / 2)
                y: Math.max(20, Math.round((parent.height - height)/2))
                width: Math.min(root.width - 54, 526)
                spacing: root.compact ? 11 : 17
                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.compact ? 54 : root.review ? 70 : 92; height: width
                    sourceSize: Qt.size(184,184)
                    source: "qrc:/seven/icons/seven-android.svg"
                }
                Column {
                    width: parent.width; spacing: 6
                    LabelText {
                        width: parent.width
                        font.pixelSize: root.compact ? 23 : 27
                        font.weight: Font.DemiBold
                        horizontalAlignment: Text.AlignHCenter
                        text: root.review ? "Instalar aplicativo?" : root.error ? "Atenção" : "Seven Android"
                    }
                    LabelText {
                        width: parent.width
                        color: root.muted; horizontalAlignment: Text.AlignHCenter
                        text: root.busy || root.error ? Phone.message
                            : root.review ? "Confira o pacote e instale apenas se confiar na origem."
                            : Phone.ready ? "Abra um APK ou acesse seu celular virtual."
                            : "Use aplicativos Android em uma janela do Seven OS."
                    }
                }
                Rectangle {
                    width: parent.width; height: packageDetails.height + 28
                    radius: 16; color: "#19283b"; border.color: "#30465c"
                    visible: root.review
                    Column {
                        id: packageDetails
                        width: parent.width - 36; anchors.centerIn: parent; spacing: 5
                        LabelText {
                            width: parent.width
                            text: Phone.package.name || ""
                            elide: Text.ElideMiddle; maximumLineCount: 1
                            font.weight: Font.DemiBold; font.pixelSize: 17
                        }
                        LabelText { width: parent.width; text: Phone.package.id || ""; color: root.accent; maximumLineCount: 2; elide: Text.ElideRight }
                        LabelText {
                            width: parent.width; color: root.muted
                            font.pixelSize: 13
                            text: [Phone.package.version ? "Versão " + Phone.package.version : "", Phone.package.size, Phone.package.architecture].filter(Boolean).join("   •   ")
                        }
                        LabelText {
                            visible: !!Phone.package.foreign
                            width: parent.width; font.pixelSize: 13; color: "#ffca85"
                            text: "Não há código x86 neste pacote. O aplicativo pode ser incompatível."
                        }
                    }
                }
                Rectangle {
                    visible: !root.busy && !root.error && !Phone.ready
                    width: parent.width; height: first.height + 26
                    radius: 14; color: "#122e35"; border.color: "#285151"
                    Column {
                        id: first
                        width: parent.width - 34; anchors.centerIn: parent; spacing: 4
                        LabelText { text: "Primeiro uso   •   Download de 2,34 GB"; color: root.accent; font.weight: Font.DemiBold }
                        LabelText {
                            width: parent.width; color: "#c2d8db"; font.pixelSize: 13
                            text: "O Seven baixará o Bliss OS 16.9.7 FOSS do SourceForge. O disco virtual usa até 8 GiB adicionais conforme você instala apps. Sem Play Store."
                        }
                    }
                }
                LabelText {
                    visible: !Phone.accelerated && !root.busy && !root.error
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: "Sem aceleração KVM. A inicialização e os apps podem ficar lentos."
                    color: "#fac289"; font.pixelSize: 13
                }
                ProgressBar {
                    visible: root.busy
                    width: parent.width
                    indeterminate: Phone.percent < 0
                    value: Math.max(0, Phone.percent) / 100
                }
                LabelText {
                    visible: root.busy && Phone.percent >= 0
                    text: Phone.percent + "%"
                    anchors.horizontalCenter: parent.horizontalCenter
                    color: root.accent
                }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter; spacing: 10
                    Action {
                        text: root.error ? "Voltar" : root.review || root.busy ? "Cancelar" : "Escolher APK"
                        onClicked: if (root.review || root.busy || root.error) Phone.dismiss(); else picker.choose(false)
                    }
                    Action {
                        visible: !root.busy && !root.error
                        primary: true
                        text: root.review ? (Phone.ready ? "Instalar e abrir" : "Baixar e instalar")
                             : Phone.ready ? "Iniciar Android" : "Baixar Android"
                        onClicked: Phone.accept()
                    }
                }
                Row {
                    visible: !root.busy && !root.error && !Phone.running
                    anchors.horizontalCenter: parent.horizontalCenter; spacing: 10
                    Action {
                        visible: !Phone.ready
                        text: root.review ? "Usar ISO local e instalar" : "Usar ISO local"
                        onClicked: picker.choose(true)
                    }
                    Action {
                        text: "Armazenamento"
                        tip: Phone.storage
                        onClicked: location.open()
                    }
                }
                LabelText {
                    visible: !root.busy && !root.error && !Phone.running && Phone.volatileStorage
                    width: parent.width; color: "#ffca85"; font.pixelSize: 13
                    horizontalAlignment: Text.AlignHCenter
                    text: "Nesta sessão, os dados ficam na RAM e serão apagados ao reiniciar. Selecione um disco para preservá-los."
                }
            }
        }
    }

    Item {
        anchors.fill: parent
        visible: root.device
        PhoneScreen {
            id: phoneScreen
            anchors.fill: parent
            anchors.topMargin: status.visible ? status.height : 0
            anchors.bottomMargin: nav.height + 14
            socketPath: Phone.socketPath
            focus: root.device
        }
        LabelText {
            width: Math.min(root.width-60, 440)
            anchors.centerIn: parent
            horizontalAlignment: Text.AlignHCenter
            visible: !phoneScreen.connected
            text: phoneScreen.error || "Conectando à tela do Android…"
        }
        Rectangle {
            id: status
            width: parent.width
            height: statusText.height + 18
            visible: Phone.state !== "active" && !!Phone.message
            color: "#173537"
            LabelText {
                id: statusText
                anchors.centerIn: parent; width: parent.width - 24
                text: Phone.message; color: root.accent; font.pixelSize: 13
                horizontalAlignment: Text.AlignHCenter
            }
        }
        Row {
            id: nav
            anchors.bottom: parent.bottom; anchors.bottomMargin: 7
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 8
            Repeater {
                model: [
                    ["back", "Voltar", 4], ["home", "Início", 3], ["apps", "Aplicativos recentes", 187],
                    ["minus", "Diminuir volume", 25], ["plus", "Aumentar volume", 24],
                    ["sun", "Acender a tela", 224]
                ]
                delegate: Action {
                    required property var modelData
                    glyph: modelData[0]; tip: modelData[1]
                    onClicked: { Phone.key(modelData[2]); phoneScreen.forceActiveFocus() }
                }
            }
            Action { glyph: "file"; tip: "Abrir outro APK"; enabled: Phone.state === "active"; onClicked: picker.choose(false) }
            Action { glyph: "power"; tip: "Desligar"; onClicked: root.confirming = true }
        }
    }
    Rectangle {
        visible: root.confirming
        anchors.fill: parent; color: "#af040b16"
        MouseArea { anchors.fill: parent }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(root.width - 36, 463); height: question.height + 44
            color: "#152238"; border.color: "#39516b"; radius: 19
            Column {
                id: question
                anchors.centerIn: parent
                width: parent.width - 36; spacing: 16
                LabelText { text: "Desligar o Android?"; font.pixelSize: 20; font.weight: Font.DemiBold }
                LabelText { width: parent.width; color: root.muted; text: "Salve o que estiver fazendo. Forçar o encerramento pode causar perda de dados." }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 8
                    Action { text: "Cancelar"; onClicked: root.confirming = false }
                    Action { text: "Forçar"; destructive: true; onClicked: { root.confirming = false; root.closeWhenOff = true; Phone.shutdown(true) } }
                    Action { text: "Desligar"; primary: true; onClicked: { root.confirming = false; root.closeWhenOff = true; Phone.shutdown(false) } }
                }
            }
        }
    }
    Rectangle {
        x: (root.width - width)/2; y: 16; width: Math.min(480, root.width-30)
        height: notice.implicitHeight + 22
        radius: 12; color: "#30485f"
        visible: disappear.running
        LabelText { id: notice; width: parent.width - 24; anchors.centerIn: parent; text: root.toast; font.pixelSize: 14 }
    }
    Timer { id: disappear; interval: 5000 }
    Shortcut { sequence: "Ctrl+O"; enabled: !root.busy && !root.review && !root.confirming && !root.error && (!Phone.running || Phone.state === "active"); onActivated: picker.choose(false) }
}
