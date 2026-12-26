import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    width: 790
    height: 580
    visible: true
    title: "Configurações"
    color: "#071021"

    readonly property var pages: ["Sistema", "Tela", "Som", "Rede e Internet", "Aplicativos",
                                  "Privacidade", "Atualizações", "Sobre"]
    property int page: 0

    function selectPage(index) {
        page = index
        if (page === 2) SevenSystem.checkAudio()
        if (page === 3) SevenSystem.checkNetwork()
    }

    component Detail: Text {
        Layout.fillWidth: true
        color: "#bbd0ed"
        font.pixelSize: 14
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }

    component Gauge: ProgressBar {
        id: gauge
        Layout.fillWidth: true
        Layout.preferredHeight: 9
        background: Rectangle { color: "#1b3050"; radius: 4 }
        contentItem: Item {
            Rectangle {
                width: gauge.visualPosition * parent.width
                height: parent.height
                color: "#5098ff"
                radius: 4
            }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 16

        Rectangle {
            Layout.preferredWidth: root.width < 670 ? 150 : 196
            Layout.fillHeight: true
            color: "#0d192e"
            radius: 12

            ListView {
                anchors.fill: parent
                anchors.margins: 8
                model: root.pages
                currentIndex: root.page
                clip: true
                spacing: 4
                delegate: Button {
                    id: category
                    required property int index
                    required property string modelData
                    width: ListView.view.width
                    height: 40
                    highlighted: root.page === index
                    text: modelData
                    onClicked: root.selectPage(index)
                    background: Rectangle {
                        color: category.highlighted ? "#155ee9" : category.hovered ? "#1a2d4f" : "transparent"
                        border.color: category.visualFocus ? "#91bdff" : "transparent"
                        radius: 8
                    }
                    contentItem: Text {
                        leftPadding: 6
                        text: category.text
                        color: "#eef5ff"
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                }
            }
        }

        ColumnLayout {
            Layout.fillHeight: true
            Layout.fillWidth: true
            spacing: 14

            Text {
                text: root.pages[root.page]
                color: "#ffffff"
                font.pixelSize: 23
                font.bold: true
            }

            ScrollView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: parent.width
                    spacing: 12

                    ColumnLayout {
                        visible: root.page === 0
                        Layout.fillWidth: true
                        spacing: 12
                        Detail { text: SevenSystem.hostname + "  •  " + SevenSystem.osName }
                        Detail { text: "Tempo ligado  " + SevenSystem.uptime }
                        Detail { text: "Memória em uso  " + Math.round(SevenSystem.memoryPercent) + "%" }
                        Gauge { value: SevenSystem.memoryPercent / 100; Accessible.name: "Memória em uso" }
                        Detail { text: "Disco em uso  " + Math.round(SevenSystem.diskPercent) + "%" }
                        Gauge { value: SevenSystem.diskPercent / 100; Accessible.name: "Disco em uso" }
                        Button { text: "Abrir Monitor"; onClicked: SevenSystem.launch("seven-monitor") }
                        RowLayout {
                            enabled: !SevenSystem.powerPending
                            Button { text: "Reiniciar"; onClicked: power.ask(true) }
                            Button { text: "Desligar"; onClicked: power.ask(false) }
                        }
                    }

                    ColumnLayout {
                        visible: root.page === 1
                        Layout.fillWidth: true
                        Detail { text: "Resolução lógica  " + Screen.width + " × " + Screen.height }
                        Detail { text: "Escala da tela  " + Math.round(Screen.devicePixelRatio * 100) + "%" }
                        Detail { text: "Plataforma gráfica  " + SevenSystem.platform }
                    }

                    ColumnLayout {
                        visible: root.page === 2 || root.page === 3
                        Layout.fillWidth: true
                        spacing: 14
                        Detail { text: root.page === 2 ? "Saída de áudio padrão" : "Interfaces de rede" }
                        Detail { text: SevenSystem.deviceStatus; font.family: "monospace" }
                        Flow {
                            Layout.fillWidth: true
                            enabled: !SevenSystem.deviceBusy
                            spacing: 6
                            Button { visible: root.page === 2; text: "−5%"; onClicked: SevenSystem.adjustVolume(-1) }
                            Button { visible: root.page === 2; text: "+5%"; onClicked: SevenSystem.adjustVolume(1) }
                            Button { visible: root.page === 2; text: "Alternar mudo"; onClicked: SevenSystem.adjustVolume(0) }
                            Button { visible: root.page === 3; text: "Ativar Wi-Fi"; onClicked: SevenSystem.setWifi(true) }
                            Button { visible: root.page === 3; text: "Desativar Wi-Fi"; onClicked: SevenSystem.setWifi(false) }
                            Button {
                                text: "Atualizar"
                                onClicked: root.page === 2 ? SevenSystem.checkAudio() : SevenSystem.checkNetwork()
                            }
                        }
                    }

                    ColumnLayout {
                        visible: root.page === 4
                        Layout.fillWidth: true
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            Image {
                                source: "qrc:/seven/icons/seven-browser.svg"
                                sourceSize: Qt.size(80, 80)
                                Layout.preferredWidth: 40
                                Layout.preferredHeight: 40
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Detail { text: "Navegador de fábrica"; font.pixelSize: 12 }
                                Detail {
                                    text: SevenSystem.isInstalled("seven-browser") ? "Seven Browser" : "Seven Browser indisponível"
                                    font.bold: true
                                    color: "#ffffff"
                                }
                            }
                            Button {
                                enabled: SevenSystem.isInstalled("seven-browser")
                                text: "Nova janela"
                                onClicked: SevenSystem.openBrowser("", true)
                            }
                        }
                        Detail { text: "Ctrl+Alt+B abre uma nova janela a partir da área de trabalho." }
                        Detail { text: SevenSystem.wineInstalled ? "Wine detectado. A compatibilidade varia por programa." : "Wine indisponível." }
                        Button { text: "Ver aplicativos locais"; onClicked: SevenSystem.launch("seven-store") }
                    }

                    ColumnLayout {
                        visible: root.page === 5
                        Layout.fillWidth: true
                        Detail { text: "Pasta pessoal  " + SevenSystem.account }
                        Detail { text: "Programas iniciados nesta sessão podem acessar seus arquivos. Use apenas instaladores de fontes confiáveis." }
                        Button { text: "Abrir pasta pessoal"; onClicked: SevenSystem.launch("seven-files") }
                    }

                    ColumnLayout {
                        visible: root.page === 6
                        Layout.fillWidth: true
                        Detail { text: SevenSystem.osName + "  •  " + SevenSystem.kernel }
                        Detail { text: "Esta imagem não possui um repositório remoto de atualizações configurado." }
                    }

                    ColumnLayout {
                        visible: root.page === 7
                        Layout.fillWidth: true
                        Detail { text: SevenSystem.osName }
                        Detail { text: "Kernel  " + SevenSystem.kernel }
                        Detail { text: "Computador  " + SevenSystem.hostname }
                        Detail { text: "Interface  Seven Desktop" }
                    }
                }
            }
            Detail { id: error; visible: text.length > 0; color: "#ff9d9d" }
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
        title: restart ? "Reiniciar o computador?" : "Desligar o computador?"
        standardButtons: Dialog.Yes | Dialog.Cancel
        Label { text: "Salve seus arquivos antes de continuar." }
        onAccepted: restart ? SevenSystem.reboot() : SevenSystem.powerOff()
    }

    Connections {
        target: SevenSystem
        function onOperationFailed(message) { error.text = message }
    }

    Timer {
        interval: 5000
        running: root.page === 0
        repeat: true
        onTriggered: SevenSystem.refresh()
    }
}
