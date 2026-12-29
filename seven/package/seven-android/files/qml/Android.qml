pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs

Window {
    id: root
    width: 764
    height: 590
    minimumWidth: 490
    minimumHeight: 370
    title: "Seven Android"
    visible: true
    color: "#0b1320"

    readonly property color ink: "#f4f8ff"
    readonly property color muted: "#b1c0d6"
    readonly property color accent: "#61dfbd"
    readonly property color amber: "#ffd098"
    readonly property bool compact: height < 510 || width < 580
    readonly property int pageWidth: Math.min(width - (compact ? 40 : 76), 632)
    readonly property int gap: compact ? 11 : 18
    readonly property string stage: Phone.state
    readonly property bool home: stage === "home"
    readonly property bool review: stage === "review"
    readonly property bool newerAndroid: review && !!Phone.package.newerAndroid
    readonly property bool arm: review && !newerAndroid && Phone.ready && !!Phone.package.armOnly
    readonly property bool checkArm: arm && !Phone.package.armChecked
    readonly property bool foreign: review && ((!!Phone.package.foreign && !arm) || newerAndroid)
    readonly property bool error: stage === "error"
    readonly property bool services: Phone.package.id === "com.google.android.gms"
    readonly property bool installing: stage === "installing"
    readonly property bool cancellable: stage === "busy" || stage === "preparing" || stage === "starting"

    function note(text) {
        notification.text = text
        hideNote.restart()
    }

    onClosing: event => {
        if (Phone.state === "installing") {
            event.accepted = false
            note("Aguarde a conclusão para fechar a janela.")
        } else if (cancellable) {
            Phone.dismiss()
        }
    }
    Connections {
        target: Phone
        function onNotify(text) { root.note(text) }
        function onChanged() {
            if (Phone.state === "complete") root.close()
        }
    }
    Dialogs.FileDialog {
        acceptLabel: "Abrir"
        rejectLabel: "Cancelar"
        id: picker
        title: "Escolher aplicativo Android"
        nameFilters: ["Pacote Android (*.apk *.APK)", "Todos os arquivos (*)"]
        property bool onlyServices: false
        function choose(servicesOnly) {
            onlyServices = servicesOnly
            title = servicesOnly ? "Escolher APK do Google Play Services" : "Escolher aplicativo Android"
            open()
        }
        onAccepted: if (onlyServices) Phone.reviewServices(selectedFile); else Phone.review(selectedFile)
    }
    Shortcut { sequence: "Ctrl+O"; enabled: root.home && !picker.visible; onActivated: picker.choose(false) }
    Shortcut {
        sequence: "Escape"
        enabled: root.review || root.cancellable || root.error
        onActivated: Phone.dismiss()
    }

    component Copy: Text {
        color: root.ink
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: root.compact ? 14 : 15
        lineHeight: 1.10
    }
    component Glyph: Image {
        required property string iconName
        source: "qrc:/seven/icons/" + iconName + ".svg"
        property int size: 22
        sourceSize: Qt.size(2 * size, 2 * size)
        width: size
        height: size
        Layout.preferredWidth: size
        Layout.preferredHeight: size
        fillMode: Image.PreserveAspectFit
        Accessible.ignored: true
    }
    component Action: AbstractButton {
        id: button
        property bool primary: false
        property string glyph
        implicitHeight: root.compact ? 40 : 46
        hoverEnabled: true
        Accessible.name: text
        background: Rectangle {
            radius: 13
            color: !button.enabled ? "#1c2838" : button.primary
                ? (button.down ? "#45bfa5" : button.hovered ? "#91f3d9" : root.accent)
                : (button.down ? "#324864" : button.hovered ? "#263953" : "#19283d")
            border.width: button.visualFocus ? 2 : 1
            border.color: button.visualFocus ? root.ink : button.enabled && button.primary ? "transparent" : "#31445f"
        }
        contentItem: Item {
            Row {
                anchors.centerIn: parent
                spacing: 9
                Glyph { visible: !!button.glyph; iconName: button.glyph || "apps"; size: 18; anchors.verticalCenter: parent.verticalCenter }
                Copy {
                    text: button.text
                    color: !button.enabled ? "#96a6bc" : button.primary ? "#06291e" : root.ink
                    font.weight: Font.DemiBold
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }
    component Card: Rectangle {
        width: parent.width
        radius: root.compact ? 14 : 18
        color: "#17263a"
        border.color: "#304258"
    }
    component Note: RowLayout {
        required property string glyph
        required property string body
        property color tint: root.muted
        width: parent.width
        spacing: 10
        Glyph { iconName: parent.glyph; size: 17; Layout.alignment: Qt.AlignTop }
        Copy { Layout.fillWidth: true; text: parent.body; color: parent.tint; font.pixelSize: 13 }
    }
    component Field: Column {
        required property string caption
        required property string value
        spacing: 3
        Copy { width: parent.width; text: parent.caption; color: root.muted; font.pixelSize: 12 }
        Copy {
            width: parent.width
            text: parent.value || "Não informada"
            font.pixelSize: 14
            font.weight: Font.DemiBold
            maximumLineCount: 3
            elide: Text.ElideRight
        }
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: "#122537" }
            GradientStop { position: 0.7; color: "#0e192a" }
            GradientStop { position: 1; color: "#0b1320" }
        }
    }

    Item {
        id: header
        anchors.top: parent.top
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.pageWidth
        height: root.compact ? 56 : 80
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 11
            Glyph { iconName: "seven-android"; size: root.compact ? 35 : 44 }
            Copy {
                anchors.verticalCenter: parent.verticalCenter
                text: "Seven Android"
                font.weight: Font.DemiBold
                font.pixelSize: root.compact ? 17 : 19
            }
        }
        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            Rectangle {
                width: 8; height: 8; radius: 4
                anchors.verticalCenter: parent.verticalCenter
                color: Phone.ready ? root.accent : "#92b6ec"
            }
            Copy {
                text: Phone.ready ? "Android pronto" : "Primeiro uso"
                color: Phone.ready ? root.accent : root.muted
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: "#293c51" }
    }

    Flickable {
        id: scroll
        anchors.top: header.bottom
        anchors.bottom: footer.top
        width: parent.width
        contentHeight: Math.max(height, page.height + root.gap * 2)
        onContentHeightChanged: {
            if (root.home && servicesToggle && servicesToggle.checked)
                contentY = Math.max(0, contentHeight - height)
        }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {
            policy: scroll.contentHeight > scroll.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }
        Connections {
            target: root
            function onStageChanged() { scroll.contentY = 0 }
        }

        Column {
            id: page
            width: root.pageWidth
            x: Math.round((scroll.width - width) / 2)
            y: Math.max(root.gap, Math.round((scroll.height - height) / 2))
            spacing: root.gap

            Item {
                visible: root.home
                width: parent.width
                height: Math.max(welcome.height, artwork.visible ? artwork.height * artwork.scale : 0)
                Column {
                    id: welcome
                    width: parent.width - (artwork.visible ? 210 * artwork.scale : 0)
                    spacing: root.compact ? 7 : 13
                    anchors.verticalCenter: parent.verticalCenter
                    Column {
                        Copy { text: "Aplicativos Android"; font.pixelSize: root.compact || servicesToggle.checked ? 23 : 31; font.weight: Font.Bold }
                        Copy { text: "em janelas do Seven"; color: root.accent; font.pixelSize: root.compact || servicesToggle.checked ? 23 : 31; font.weight: Font.Bold }
                    }
                    Copy {
                        visible: !servicesToggle.checked
                        width: parent.width
                        color: root.muted
                        text: "O Android e o Seven OS compartilham o mesmo kernel Linux."
                    }
                }
                Item {
                    id: artwork
                    visible: !root.compact && parent.width > 550
                    scale: servicesToggle.checked ? 0.4 : 1
                    transformOrigin: Item.Right
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 190
                    height: 142
                    Accessible.ignored: true
                    Rectangle {
                        x: 42; y: 8; width: 136; height: 100; radius: 14
                        color: "#213e55"; border.color: "#446a82"
                        Row {
                            x: 13; y: 10; spacing: 5
                            Repeater {
                                model: 3
                                Rectangle { width: 5; height: 5; radius: 3; color: "#9ec2d4" }
                            }
                        }
                    }
                    Rectangle {
                        x: 8; y: 35; width: 144; height: 99; radius: 14
                        border.color: "#508a88"
                        gradient: Gradient {
                            GradientStop { position: 0; color: "#245457" }
                            GradientStop { position: 1; color: "#162f42" }
                        }
                        Rectangle { x: 13; y: 12; width: 43; height: 4; radius: 2; color: "#84cfc5" }
                        Row {
                            x: 13; y: 29; spacing: 8
                            Repeater {
                                model: ["#70dfbd", "#91b8ff", "#e0b5fb"]
                                Column {
                                    required property string modelData
                                    spacing: 7
                                    Rectangle { width: 34; height: 34; radius: 10; color: parent.modelData }
                                    Rectangle { width: 29; height: 3; radius: 2; color: "#86a3b7" }
                                    Rectangle { width: 19; height: 3; radius: 2; color: "#537d90" }
                                }
                            }
                        }
                    }
                }
            }

            Column {
                visible: root.review
                width: parent.width
                spacing: 5
                Copy {
                    width: parent.width
                    text: root.foreign ? "Aplicativo incompatível" : root.checkArm ? "Verificar suporte a ARM?"
                        : root.services ? "Instalar serviço?" : "Instalar aplicativo?"
                    font.pixelSize: root.compact ? 22 : 27
                    font.weight: Font.DemiBold
                }
                Copy {
                    width: parent.width
                    color: root.foreign || Phone.package.unverified ? root.amber : root.muted
                    text: root.newerAndroid ? "Este aplicativo exige uma versão mais recente do Android."
                        : root.foreign ? "Este APK exige outra arquitetura. Escolha um APK x86, x86-64 ou universal."
                        : root.checkArm ? "O Seven iniciará o Android para verificar se existe um tradutor para este APK. Nada será instalado nesta etapa."
                        : Phone.package.unverified ? "O Seven Guard não conseguiu verificar o APK. Continue somente se confiar na origem."
                                       : "Confirme apenas se você confiar na origem deste APK."
                }
            }
            Card {
                visible: root.review
                height: details.height + (root.compact ? 24 : 36)
                Column {
                    id: details
                    anchors.centerIn: parent
                    width: parent.width - 36
                    spacing: root.compact ? 9 : 14
                    RowLayout {
                        width: parent.width
                        spacing: 13
                        Glyph { iconName: "file"; size: root.compact ? 34 : 42 }
                        Column {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            spacing: 3
                            Copy {
                                width: parent.width
                                text: Phone.package.name || ""
                                font.pixelSize: 17
                                font.weight: Font.DemiBold
                                maximumLineCount: 1
                                elide: Text.ElideMiddle
                            }
                            Copy { width: parent.width; text: Phone.package.id || ""; color: root.accent; font.pixelSize: 14 }
                        }
                    }
                    Rectangle { width: parent.width; height: 1; color: "#304258" }
                    Row {
                        width: parent.width
                        Field { width: parent.width * 0.32; caption: "Versão"; value: Phone.package.version || "" }
                        Field { width: parent.width * 0.28; caption: "Tamanho"; value: Phone.package.size || "" }
                        Field { width: parent.width * 0.40; caption: "Arquitetura"; value: Phone.package.architecture || "" }
                    }
                }
            }
            Card {
                visible: (root.home || root.review) && !root.foreign && (!Phone.ready || root.home)
                height: infoRow.height + (root.compact ? 22 : 34)
                color: "#122e35"
                border.color: "#295255"
                RowLayout {
                    id: infoRow
                    width: parent.width - 36
                    anchors.centerIn: parent
                    spacing: 15
                    Rectangle {
                        visible: !root.compact
                        Layout.alignment: Qt.AlignTop
                        width: 38; height: 38; radius: 12
                        color: "#214c51"
                        Glyph { iconName: Phone.ready ? "apps" : "download"; anchors.centerIn: parent }
                    }
                    Column {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: 5
                        Copy {
                            width: parent.width
                            color: root.accent
                            font.weight: Font.DemiBold
                            text: Phone.ready ? "Instale um APK" : root.compact
                                ? "Download de 1,04 GB • Reserve 4 GiB livres" : "Preparação inicial"
                        }
                        Copy {
                            width: parent.width
                            color: "#c8dedd"
                            font.pixelSize: 14
                            text: Phone.ready ? "Escolha um APK para conferir a versão e a compatibilidade antes de instalar."
                                : (root.compact ? "Você só precisa de internet na primeira vez."
                                                : "O Seven baixa 1,04 GB pela internet apenas na primeira vez. Reserve 4 GiB livres.")
                                  + (root.home ? " Ao terminar, o Seven abre as configurações do Android." : "")
                        }
                    }
                }
            }
            Note {
                visible: (root.home || root.review) && !root.foreign
                glyph: "info"
                body: root.services ? "Serviço em segundo plano. O nome do pacote não comprova a autoria. Confira a origem do APK antes de continuar."
                    : root.arm ? "A tradução de instruções ARM depende do ambiente Android. Alguns aplicativos podem não funcionar."
                    : root.home ? "O Android vem sem a Play Store. Use apenas APKs de fontes confiáveis."
                                : "Este aplicativo abrirá em uma janela do Seven. O Android vem sem a Play Store."
            }
            Column {
                visible: root.home
                width: parent.width
                spacing: 10
                Action {
                    id: servicesToggle
                    glyph: "cloud-sync"
                    width: parent.width
                    text: checked ? "Google Play Services    −" : "Google Play Services    +"
                    checkable: true
                    onToggled: if (!checked) scroll.contentY = 0
                }
                Copy {
                    visible: servicesToggle.checked
                    width: parent.width
                    color: root.muted
                    text: "O serviço funciona em segundo plano, sem atalho. Prefira um APK x86-64 ou universal de fonte confiável. A sincronização depende de outros componentes do Google."
                }
                RowLayout {
                    visible: servicesToggle.checked
                    width: parent.width
                    spacing: 10
                    Action { text: "Abrir Uptodown"; Layout.fillWidth: true; onClicked: Phone.servicesPage(false) }
                    Action { text: "Versão para PC"; Layout.fillWidth: true; onClicked: Phone.servicesPage(true) }
                    Action { text: "Selecionar APK"; Layout.fillWidth: true; onClicked: picker.choose(true) }
                }
            }
            Note {
                visible: Phone.volatileStorage && (root.home || root.review) && !root.foreign
                glyph: "drive"
                tint: root.amber
                body: "Sessão temporária. Aplicativos e dados do Android serão apagados ao reiniciar."
            }

            Column {
                visible: root.error || root.cancellable || root.installing
                width: parent.width
                spacing: root.gap
                Rectangle {
                    width: 54; height: 54; radius: 17
                    color: root.error ? "#49352e" : "#214c51"
                    Glyph {
                        anchors.centerIn: parent
                        iconName: root.error ? "info" : root.stage === "preparing" ? "download" : "apps"
                        size: 26
                    }
                }
                Copy {
                    width: parent.width
                    font.pixelSize: root.compact ? 22 : 27
                    font.weight: Font.DemiBold
                    text: root.error ? "Não foi possível continuar"
                        : root.installing ? (!Phone.package.id ? "Abrindo configurações" : Phone.package.known ? "Abrindo aplicativo" : "Instalando aplicativo")
                        : root.stage === "starting" ? "Iniciando o Android"
                        : root.stage === "preparing" ? "Preparando o Android" : "Aguarde um momento"
                }
                Copy { width: parent.width; text: Phone.message; color: root.error ? root.amber : root.muted }
                RowLayout {
                    visible: !root.error
                    width: parent.width
                    spacing: 15
                    ProgressBar {
                        id: bar
                        Layout.fillWidth: true
                        indeterminate: Phone.percent < 0
                        value: Math.max(0, Phone.percent) / 100
                        Accessible.name: Phone.message
                        background: Rectangle { implicitHeight: 7; radius: 4; color: "#263953" }
                        contentItem: Item {
                            implicitHeight: 7
                            Rectangle {
                                width: parent.width * (bar.indeterminate ? 0.28 : bar.visualPosition)
                                height: parent.height
                                radius: 4; color: root.accent
                                x: bar.indeterminate ? (parent.width - width) * phase : 0
                                property real phase: 0
                                SequentialAnimation on phase {
                                    running: bar.visible && bar.indeterminate
                                    loops: Animation.Infinite
                                    NumberAnimation { to: 1; duration: 850; easing.type: Easing.InOutSine }
                                    NumberAnimation { to: 0; duration: 850; easing.type: Easing.InOutSine }
                                }
                            }
                        }
                    }
                    Copy { visible: !bar.indeterminate; text: Phone.percent + "%"; color: root.accent }
                }
            }
        }
    }

    Item {
        id: footer
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.pageWidth
        height: root.compact ? 64 : 88
        Rectangle { width: parent.width; height: 1; color: "#293c51" }
        RowLayout {
            width: parent.width
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12
            Action {
                objectName: "secondary"
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                visible: root.home || root.review
                text: root.review ? "Cancelar" : !Phone.ready ? "Preparar Android"
                    : root.compact ? "Configurações" : "Configurações do Android"
                glyph: root.home ? (Phone.ready ? "apps" : "download") : ""
                onClicked: if (root.home) Phone.accept(); else Phone.dismiss()
            }
            Action {
                objectName: "primary"
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                visible: root.home || root.review || root.error || root.cancellable
                enabled: !root.foreign
                primary: !root.cancellable
                text: root.home ? "Escolher APK" : root.error ? "Voltar" : root.review
                    ? (root.checkArm ? "Verificar suporte" : Phone.ready ? (root.services ? "Instalar serviço" : "Instalar e abrir") : "Preparar e instalar") : "Cancelar"
                onClicked: {
                    if (root.home) picker.choose(false)
                    else if (root.review && !root.foreign) Phone.accept()
                    else Phone.dismiss()
                }
            }
            Copy {
                visible: root.installing
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                color: root.muted
                text: root.services ? "Aguarde a confirmação do Android." : "Esta janela fechará quando o aplicativo abrir."
            }
        }
    }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 8
        width: root.pageWidth
        height: notification.height + 24
        radius: 12
        color: "#2c415a"
        visible: hideNote.running
        Copy { id: notification; width: parent.width - 30; anchors.centerIn: parent; horizontalAlignment: Text.AlignHCenter }
    }
    Timer { id: hideNote; interval: 4500 }
}
