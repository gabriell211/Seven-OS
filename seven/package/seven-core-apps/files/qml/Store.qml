import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs

Window {
    id: root
    width: 800
    height: 560
    visible: true
    title: "Seven Store"
    color: "#071021"

    readonly property var catalog: [
        { title: "Seven Browser", description: "Navegador de fábrica para links HTTP e HTTPS.", command: "seven-browser" },
        { title: "Arquivos", description: "Navegue pelas pastas e abra programas.", command: "seven-files" },
        { title: "Configurações", description: "Consulte o sistema e ajuste som e Wi-Fi.", command: "seven-settings" },
        { title: "Terminal", description: "Abra o terminal de comandos.", command: "seven-terminal" },
        { title: "Monitor do Sistema", description: "Veja o uso de memória, processador e disco.", command: "seven-monitor" }
    ]

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            Column {
                Text { text: "Seven Store"; color: "#fff"; font.pixelSize: 23; font.bold: true }
                Text { text: "Aplicativos desta imagem"; color: "#93b4df"; font.pixelSize: 12 }
            }
            Item { Layout.fillWidth: true }
            TextField {
                id: search
                Layout.preferredWidth: Math.min(root.width * 0.43, 300)
                focus: true
                placeholderText: "Pesquisar aplicativos"
                Accessible.name: placeholderText
            }
        }

        ListView {
            id: apps
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 6
            clip: true
            model: root.catalog.filter(app => (app.title + " " + app.description).toLowerCase()
                                       .includes(search.text.trim().toLowerCase()))
            ScrollBar.vertical: ScrollBar {}
            Text {
                anchors.centerIn: parent
                text: "Nenhum aplicativo encontrado"
                color: "#b0c7de"
                visible: apps.count === 0
            }
            delegate: Rectangle {
                required property var modelData
                readonly property bool installed: SevenSystem.isInstalled(modelData.command)
                width: apps.width - 14
                height: Math.max(68, details.implicitHeight + 20)
                radius: 12
                color: "#0d192e"

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 12
                    Image {
                        visible: modelData.command === "seven-browser"
                        source: visible ? "qrc:/seven/icons/seven-browser.svg" : ""
                        sourceSize: Qt.size(80, 80)
                        Layout.preferredWidth: 40
                        Layout.preferredHeight: 40
                    }
                    ColumnLayout {
                        id: details
                        Layout.fillWidth: true
                        Text { text: modelData.title; color: "#fff"; font.pixelSize: 15; font.bold: true }
                        Text {
                            Layout.fillWidth: true
                            text: modelData.description
                            color: "#a5bddb"
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                        }
                    }
                    Button {
                        text: installed ? "Abrir" : "Ausente"
                        enabled: installed
                        Accessible.name: text + " " + modelData.title
                        onClicked: {
                            feedback.text = ""
                            SevenSystem.launch(modelData.command)
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: SevenSystem.wineInstalled
                      ? "Selecionar um .exe ou .msi local para abrir com Wine. A compatibilidade varia por programa."
                      : "O Wine ou o instalador local está indisponível nesta imagem."
                color: "#b4cdeb"
                font.pixelSize: 13
            }
            Button {
                text: "Escolher instalador"
                enabled: SevenSystem.wineInstalled
                onClicked: {
                    feedback.text = ""
                    installer.open()
                }
            }
        }
        Text {
            id: feedback
            Layout.fillWidth: true
            visible: text.length > 0
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            color: "#f1c981"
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
        anchors.centerIn: parent
        width: Math.min(root.width - 30, 460)
        standardButtons: Dialog.Yes | Dialog.Cancel
        Label {
            text: installer.selectedFile.toString() + "\n\nO programa terá acesso aos seus arquivos. Continue apenas se confiar na origem."
            textFormat: Text.PlainText
            wrapMode: Text.WrapAnywhere
        }
        onAccepted: {
            if (SevenSystem.installWindows(installer.selectedFile))
                feedback.text = "Solicitação enviada ao Wine. Aguarde a janela do instalador."
        }
    }

    Connections {
        target: SevenSystem
        function onOperationFailed(message) { feedback.text = message }
    }
}
