import QtQuick
import QtQuick.Window

Window {
    id: root
    visible: true
    width: 1040; height: 666
    minimumWidth: 620; minimumHeight: 435
    color: "#f6f8fc"
    title: welcome ? tr2("Boas-vindas ao Seven OS", "Welcome to Seven OS") : "Instalar Seven OS"
    onClosing: close => { if (Setup.active && Setup.stage !== "unknown") close.accepted = false }

    readonly property bool welcome: Setup.welcome
    readonly property bool compact: width < 840 || height < 570
    readonly property int pad: compact ? 22 : Math.min(56, width * .044)
    readonly property color ink: "#102542"
    readonly property color muted: "#526580"
    readonly property color brand: "#165dcc"
    readonly property color line: "#d5dfea"
    readonly property var disk: Setup.selection
    readonly property var state: Setup.stage
    readonly property var running: ["verify", "write", "partition", "resize", "sync"]
    property string localeCode: "pt_BR.UTF-8"
    property string keymap: "br"
    property string displayName: ""
    property string wallpaper: "laguna"
    property bool lightMode: false
    property bool acknowledged: false
    property string word: ""
    property int intro: 0
    property string savingError: ""
    readonly property int step: welcome ? intro : root.state === "done" ? 3 : Setup.active ? 2 : root.state === "review" ? 1 : 0
    readonly property var steps: welcome ? [tr2("Idioma", "Language"), tr2("Teclado", "Keyboard"),
                                            tr2("Perfil", "Profile"), tr2("Tudo pronto", "All set")]
                                         : ["Disco", "Revisão", "Instalação", "Conclusão"]
    function tr2(br, en) { return localeCode === "pt_BR.UTF-8" ? br : en }
    function nameOf(d) { return d.model || d.path || "Disco local" }
    function art(name) { return "qrc:/art/icons/" + name + ".svg" }
    function scenery(key) { return "qrc:/art/wallpapers/" + key + (key === "aurora" ? ".svg" : ".jpg") }
    function next() {
        if (welcome) {
            if (intro < 2) ++intro
            else if (intro === 2) {
                if (Setup.saveProfile(displayName, localeCode, keymap, wallpaper, lightMode)) ++intro
                else savingError = tr2("Não foi possível salvar o perfil.", "Could not save your profile.")
            } else root.close()
        } else if (state === "select") Setup.review()
        else if (state === "review") Setup.start(word, acknowledged)
        else if (state === "done") Setup.reboot()
        else if (state === "failed") Setup.connectInstaller()
    }
    function previous() {
        if (welcome && intro > 0 && intro < 3) --intro
        else if (state === "review") Setup.back()
        else root.close()
    }
    onActiveFocusItemChanged: {
        const target = activeFocusItem
        if (!target || !contentLoader.item) return
        for (let node = target; node; node = node.parent) {
            if (node === contentLoader.item) {
                const y = target.mapToItem(scroller.contentItem, 0, 0).y
                const top = Math.max(0, y - 6)
                const bottom = y + target.height + 6
                if (top < scroller.contentY) scroller.contentY = top
                else if (bottom > scroller.contentY + scroller.height)
                    scroller.contentY = bottom - scroller.height
                break
            }
        }
    }
    onStateChanged: { word = ""; acknowledged = false }
    Shortcut { sequence: "Escape"; enabled: !Setup.active; onActivated: root.previous() }

    component Label: Text {
        color: root.ink
        font.pixelSize: root.compact ? 14 : 16
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        renderType: Text.NativeRendering
    }
    component Note: Label {
        color: root.muted
        font.pixelSize: root.compact ? 13 : 15
        lineHeight: 1.12
    }
    component Tap: Rectangle {
        id: control
        property string description
        readonly property bool over: pointer.containsMouse || activeFocus
        signal pressedByUser()
        activeFocusOnTab: true
        Behavior on color { ColorAnimation { duration: 110 } }
        Accessible.role: Accessible.Button
        Accessible.name: description
        Accessible.onPressAction: if (enabled) pressedByUser()
        Keys.onSpacePressed: event => { if (enabled && !event.isAutoRepeat) pressedByUser() }
        Keys.onReturnPressed: event => { if (enabled && !event.isAutoRepeat) pressedByUser() }
        Keys.onEnterPressed: event => { if (enabled && !event.isAutoRepeat) pressedByUser() }
        MouseArea {
            id: pointer
            anchors.fill: parent
            enabled: control.enabled
            hoverEnabled: true
            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: { control.forceActiveFocus(); control.pressedByUser() }
        }
        Rectangle {
            anchors.fill: parent; anchors.margins: 2; radius: Math.max(1, parent.radius - 2)
            visible: control.activeFocus && !pointer.containsMouse; color: "transparent"; border.width: 2; border.color: "#487dcc"
        }
    }
    component Action: Tap {
        id: action
        property bool primary: false
        property bool danger: false
        property string text
        property string symbol: ""
        description: text
        height: root.compact ? 38 : 44
        width: Math.ceil(words.implicitWidth + (symbol ? 35 : 0) + (root.compact ? 26 : 40))
        radius: 10
        color: primary ? (!enabled ? "#dce4ef" : danger ? (over ? "#a7192d" : "#bf2536")
                      : (over ? "#114fac" : root.brand)) : over ? "#e7edf6" : "transparent"
        Row {
            anchors.centerIn: parent; spacing: 9
            Image { width: visible ? 18 : 0; height: 18; visible: action.symbol !== ""
                source: visible ? root.art(action.symbol) : ""; anchors.verticalCenter: parent.verticalCenter }
            Label { id: words; text: action.text; font.weight: Font.DemiBold
                color: action.primary ? action.enabled ? "white" : "#657994" : root.ink }
        }
    }
    component Choice: Tap {
        id: choice
        property string name
        property string detail: ""
        property string symbol: ""
        property string value: ""
        property bool selected: false
        description: name + " " + detail + " " + value
        Accessible.role: Accessible.RadioButton
        Accessible.checked: selected
        width: parent.width; height: root.compact ? 56 : 72
        radius: 13
        border.color: selected ? root.brand : over && enabled ? "#8daedc" : root.line
        border.width: selected ? 2 : 1
        color: !enabled ? "#edf1f6" : selected ? "#e9f2ff" : "white"
        Image { id: symbolImage; visible: choice.symbol !== ""; source: visible ? root.art(choice.symbol) : ""
            x: 17; anchors.verticalCenter: parent.verticalCenter; width: visible ? 24 : 0; height: width }
        Column {
            x: choice.symbol ? 55 : 17
            width: Math.max(8, amount.x - x - 10)
            anchors.verticalCenter: parent.verticalCenter
            spacing: 3
            Label { width: parent.width; text: choice.name; color: choice.enabled ? root.ink : root.muted
                font.weight: Font.DemiBold; maximumLineCount: 1; elide: Text.ElideRight }
            Note { width: parent.width; text: choice.detail; font.pixelSize: root.compact ? 12 : 13
                visible: !!text; maximumLineCount: 1; elide: Text.ElideMiddle }
        }
        Label {
            id: amount; text: choice.value; color: root.muted; font.pixelSize: root.compact ? 12 : 15
            anchors.right: mark.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
        }
        Rectangle {
            id: mark; width: 20; height: 20; radius: 10; anchors.right: parent.right; anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            color: choice.selected ? root.brand : "transparent"
            border.color: choice.selected ? root.brand : root.line; border.width: 2
            Image { anchors.centerIn: parent; width: 14; height: 14; visible: choice.selected; source: root.art("check") }
        }
    }
    component Field: Rectangle {
        id: field
        property alias input: entry
        property string hint
        width: parent.width; height: root.compact ? 39 : 48; radius: 10
        color: "white"; border.color: entry.activeFocus ? root.brand : root.line; border.width: entry.activeFocus ? 2 : 1
        Note { x: 14; width: parent.width-28; anchors.verticalCenter: parent.verticalCenter
            visible: entry.text === "" && !entry.preeditText; text: field.hint; elide: Text.ElideRight; maximumLineCount: 1 }
        TextInput {
            id: entry; anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
            verticalAlignment: TextInput.AlignVCenter; selectByMouse: true; activeFocusOnTab: true
            color: root.ink; selectionColor: root.brand; font.pixelSize: root.compact ? 15 : 17
            clip: true; maximumLength: 40; Accessible.name: field.hint
        }
    }

    Item {
        id: rail; height: parent.height
        width: root.width < 740 ? 0 : Math.round(Math.min(root.width * 0.326, 415))
        visible: width > 0; clip: true
        Image {
            anchors.fill: parent; source: root.scenery(root.wallpaper)
            asynchronous: true; fillMode: Image.PreserveAspectCrop
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0; color: "#ed092044" }
                GradientStop { position: 0.55; color: "#b7082245" }
                GradientStop { position: 1; color: "#27081a35" }
            }
        }
        Row {
            id: brandRow
            x: root.pad * .78; y: root.compact ? 22 : 38; spacing: 11
            Image { source: root.art("seven"); width: 42; height: width }
            Label { anchors.verticalCenter: parent.verticalCenter; text: "Seven OS"
                color: "white"; font.pixelSize: 26; font.weight: Font.DemiBold }
        }
        Column {
            anchors.left: brandRow.left; anchors.leftMargin: 6
            y: Math.max(brandRow.y + 77, parent.height * 0.245)
            Repeater {
                model: root.steps
                delegate: Item {
                    required property string modelData
                    required property int index
                    width: rail.width - x; height: Math.min(76, root.height * 0.117)
                    Rectangle {
                        x: 15; y: 32; width: 2; height: parent.height - 32; visible: index < 3
                        color: index < root.step ? "#7fe6dc" : "#55d3e6ff"
                    }
                    Rectangle {
                        width: 32; height: 32; radius: 16
                        color: index < root.step ? "#85eedf" : index === root.step ? "white" : "transparent"
                        border.color: "#b3d1ee"; border.width: index > root.step ? 1 : 0
                        Image { anchors.centerIn: parent; visible: index < root.step; source: root.art("check-dark"); width: 18; height: 18 }
                        Label { anchors.centerIn: parent; visible: index >= root.step; text: index + 1
                            color: index === root.step ? "#0d3c75" : "white"; font.bold: true; font.pixelSize: 15 }
                    }
                    Label { text: modelData; x: 46; height: 32; verticalAlignment: Text.AlignVCenter
                        font.pixelSize: root.compact ? 16 : 18; font.weight: index === root.step ? Font.Bold : Font.Medium
                        color: index <= root.step ? "white" : "#dae7fb" }
                }
            }
        }
    }

    Item {
        id: body; anchors.left: rail.right; anchors.right: parent.right; height: parent.height
        Item {
            id: page; x: root.pad; width: parent.width - 2 * x
            y: root.compact ? 21 : Math.min(52, root.height * 0.068)
            height: footer.y - y - 13
            Label {
                id: eyebrow; font.pixelSize: root.compact ? 11 : 12; font.letterSpacing: 1.7
                color: root.brand; font.bold: true
                text: (welcome ? root.tr2("PRIMEIRO ACESSO", "FIRST SIGN-IN") : "INSTALAÇÃO") + "   /   0" + (root.step + 1) + tr2(" DE 04", " OF 04")
            }
            Label {
                id: heading; y: eyebrow.height + (root.compact ? 8 : 13); width: parent.width
                font.pixelSize: root.compact ? 26 : 34; font.letterSpacing: -.9; font.weight: Font.Bold
                text: welcome ? [tr2("Escolha seu idioma", "Choose your language"), tr2("Como é seu teclado?", "Choose a keyboard layout"),
                    tr2("Deixe do seu jeito", "Make it yours"), tr2("Boas-vindas ao Seven OS", "Welcome to Seven OS")][intro]
                    : root.state === "review" ? "Revise antes de apagar" : root.state === "done" ? "Seven OS instalado"
                    : root.state === "failed" ? "Não foi possível continuar" : Setup.active ? "Instalando o Seven OS" : "Onde instalar o Seven OS?"
            }
            Flickable {
                id: scroller; anchors.top: heading.bottom; anchors.topMargin: root.compact ? 10 : 16
                anchors.bottom: parent.bottom; width: parent.width; clip: true
                boundsBehavior: Flickable.StopAtBounds; contentWidth: width; contentHeight: contentLoader.height + 8
                Loader {
                    id: contentLoader; width: parent.width
                    onLoaded: { scroller.contentY = 0; appear.restart() }
                    NumberAnimation { id: appear; target: contentLoader; property: "opacity"; from: .55; to: 1; duration: 140 }
                    sourceComponent: welcome ? [language, keyboard, profile, ready][intro] : root.state === "review" ? review
                        : Setup.active ? progress : root.state === "failed" ? failure : root.state === "done" ? complete : drives
                }
                ScrollBarHelper { view: scroller }
            }
        }
        Item {
            id: footer; x: root.pad; width: page.width; height: root.compact ? 64 : 86
            anchors.bottom: parent.bottom
            Rectangle { width: parent.width; height: 1; color: root.line }
            Action {
                objectName: "back"; x: -10; anchors.verticalCenter: parent.verticalCenter
                visible: !Setup.active || root.state === "unknown"
                symbol: root.step > 0 && root.step < 3 ? "back-dark" : ""
                text: welcome ? (intro === 0 ? tr2("Depois", "Later") : tr2("Voltar", "Back"))
                      : root.state === "done" ? "Fechar" : root.state === "review" ? "Voltar" : "Sair"
                onPressedByUser: root.previous()
                enabled: !welcome || intro < 3
                opacity: enabled ? 1 : 0
            }
            Action {
                objectName: "continue"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                primary: true; danger: !welcome && root.state === "review"
                visible: !Setup.active && root.state !== "loading"
                enabled: welcome ? (intro !== 2 || Setup.validName(displayName))
                    : !Setup.busy && (root.state === "select" ? !!disk.path : root.state === "review" ? acknowledged && word === "APAGAR" : true)
                text: welcome ? [tr2("Continuar", "Continue"), tr2("Continuar", "Continue"), tr2("Salvar perfil", "Save profile"),
                    tr2("Abrir área de trabalho", "Open desktop")][intro] : root.state === "done" ? "Reiniciar agora"
                    : root.state === "failed" ? "Tentar novamente" : root.state === "review" ? "Apagar e instalar" : "Continuar"
                onPressedByUser: root.next()
            }
            Note {
                visible: Setup.active && root.state !== "unknown"; anchors.centerIn: parent; width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: root.state === "unknown" ? "A instalação pode estar em andamento." : "Mantenha o computador ligado e a mídia conectada."
            }
        }
    }

    Component {
        id: drives
        Column {
            spacing: root.compact ? 9 : 13
            Note {
                width: parent.width
                text: "Escolha um disco inteiro. O instalador cria as partições e usa o espaço disponível automaticamente."
            }
            Item {
                width: parent.width; height: root.compact ? 32 : 40
                Label {
                    anchors.verticalCenter: parent.verticalCenter; font.weight: Font.DemiBold
                    text: "Discos encontrados" + (Setup.disks.length ? "  (" + Setup.disks.length + ")" : "")
                }
                Action {
                    objectName: "refresh"; anchors.right: parent.right; anchors.rightMargin: -10
                    anchors.verticalCenter: parent.verticalCenter
                    height: parent.height; text: "Atualizar"; symbol: "reload-dark"
                    enabled: !Setup.busy; onPressedByUser: Setup.connectInstaller()
                }
            }
            Repeater {
                model: Setup.disks
                delegate: Choice {
                    required property var modelData
                    required property int index
                    objectName: "disk-" + index
                    name: root.nameOf(modelData)
                    symbol: "drive-dark"
                    detail: modelData.path + "   ·   " + (modelData.reason || [modelData.transport, modelData.serial].filter(Boolean).join("   ·   ") || "Local")
                    value: Setup.capacity(modelData.size)
                    selected: root.disk.path === modelData.path
                    enabled: !modelData.reason
                    onPressedByUser: Setup.choose(index)
                }
            }
            Note {
                width: parent.width; visible: !Setup.disks.length
                text: Setup.busy ? "Procurando discos e verificando a mídia…" : "Nenhum disco encontrado. Conecte um disco e clique em Atualizar."
            }
            Row {
                width: parent.width; spacing: 9; visible: !Setup.busy
                Image { width: 18; height: 18; source: root.art("info-dark") }
                Note {
                    width: parent.width - 30
                    text: "Imagem de " + Setup.capacity(Setup.size) + "   ·   " + (Setup.layout === "apfs" ? "Sistema APFS e dados ext4" : "Sistema ext4")
                }
            }
        }
    }

    Component {
        id: review
        Column {
            spacing: root.compact ? 10 : 17
            Choice {
                enabled: false; selected: true; symbol: "drive-dark"
                name: root.nameOf(root.disk); value: Setup.capacity(root.disk.size || 0)
                detail: [root.disk.path, root.disk.transport, root.disk.serial].filter(Boolean).join("   ·   ")
            }
            Note {
                width: parent.width
                text: Setup.layout === "apfs"
                    ? "O disco receberá a inicialização UEFI, o Seven OS em APFS somente leitura e uma partição ext4 para seus dados e alterações."
                    : "O disco receberá a inicialização UEFI e o Seven OS em ext4. O espaço restante será incorporado ao sistema."
            }
            Rectangle {
                width: parent.width; height: warning.height + 26; radius: 12; color: "#ffebeb"
                Label {
                    id: warning; width: parent.width - 30; anchors.centerIn: parent
                    color: "#941e32"; font.weight: Font.DemiBold
                    text: "Todos os arquivos, sistemas e partições de " + (root.disk.path || "") + " serão apagados. Essa ação é irreversível."
                }
            }
            Tap {
                objectName: "agree"; width: parent.width; height: Math.max(30, consent.height + 6)
                description: consent.text; color: "transparent"; radius: 6
                Accessible.role: Accessible.CheckBox; Accessible.checked: root.acknowledged
                onPressedByUser: root.acknowledged = !root.acknowledged
                Rectangle {
                    width: 21; height: 21; radius: 6; anchors.verticalCenter: parent.verticalCenter
                    color: root.acknowledged ? root.brand : "white"; border.color: root.acknowledged ? root.brand : "#8599b6"
                    Image { anchors.centerIn: parent; width: 15; height: width; source: root.art("check"); visible: root.acknowledged }
                }
                Label { id: consent; x: 32; width: parent.width - x; anchors.verticalCenter: parent.verticalCenter
                    text: "Conferi o disco e autorizo a exclusão de todos os dados." }
            }
            Field {
                hint: "Digite APAGAR para confirmar"
                input.objectName: "confirmation"; input.maximumLength: 32
                input.text: root.word
                input.onTextEdited: root.word = input.text
            }
            Note {
                visible: root.word.length > 0 && root.word !== "APAGAR"
                text: "Use APAGAR em letras maiúsculas, sem espaços."
                color: "#941e32"
            }
        }
    }

    Component {
        id: progress
        Column {
            id: transfer
            readonly property int current: root.running.indexOf(root.state)
            readonly property real ratio: Setup.size > 0 ? Setup.written / Setup.size : 0
            spacing: root.compact ? 10 : 18
            Note {
                width: parent.width
                text: root.state === "unknown" ? "Reconectando ao serviço. Não desligue o computador."
                    : "Destino   ·   " + root.nameOf(root.disk) + (root.disk.model ? "   " + root.disk.path : "")
            }
            Rectangle {
                width: parent.width; height: root.compact ? 85 : 110; radius: 15
                color: "#e7effe"
                Label {
                    x: 19; y: root.compact ? 11 : 19; font.weight: Font.DemiBold
                    text: transfer.current < 1 ? "Preparando a instalação" : "Cópia do sistema"
                }
                Label {
                    anchors.right: parent.right; anchors.rightMargin: 19; y: root.compact ? 8 : 15
                    color: root.brand; font.pixelSize: root.compact ? 19 : 23; font.bold: true
                    text: transfer.current < 1 ? "" : transfer.current > 1 ? "100%" : Math.floor(transfer.ratio * 100) + "%"
                }
                Rectangle {
                    id: track
                    x: 19; width: parent.width - x * 2; y: parent.height * .48
                    height: 8; radius: 4; color: "#c6d8f6"; clip: true
                    Rectangle {
                        height: parent.height; radius: 4; color: root.brand
                        width: parent.width * (transfer.current < 1 ? .22 : transfer.current > 1 ? 1 : transfer.ratio)
                        x: transfer.current < 1 ? pulse * (track.width - width) : 0
                        property real pulse: 0
                        SequentialAnimation on pulse {
                            running: transfer.current < 1; loops: Animation.Infinite
                            NumberAnimation { to: 1; duration: 950; easing.type: Easing.InOutSine }
                            NumberAnimation { to: 0; duration: 950; easing.type: Easing.InOutSine }
                        }
                    }
                }
                Note {
                    x: 19; width: parent.width - 38; anchors.top: track.bottom; anchors.topMargin: root.compact ? 8 : 11
                    text: transfer.current < 1 ? (root.state === "unknown" ? "Aguardando resposta…" : "Validando a mídia e o destino…")
                        : (transfer.current > 1 ? Setup.capacity(Setup.size) + " copiados" : Setup.capacity(Setup.written) + " de " + Setup.capacity(Setup.size))
                }
            }
            Column {
                width: parent.width
                Repeater {
                    model: ["Verificar a imagem e o disco", "Copiar arquivos do Seven OS", "Ajustar a tabela de partições",
                            "Expandir o espaço disponível", "Sincronizar o disco"]
                    delegate: Item {
                        required property int index
                        required property string modelData
                        property bool now: index === transfer.current
                        property bool past: index < transfer.current
                        width: parent.width; height: root.compact ? 32 : 43
                        Rectangle {
                            width: 22; height: width; radius: 11; anchors.verticalCenter: parent.verticalCenter
                            color: parent.past ? "#99e9d2" : parent.now ? "#c4dafc" : "transparent"
                            border.width: parent.now || parent.past ? 0 : 1; border.color: "#b6c5da"
                            Image { visible: parent.parent.past; source: root.art("check-dark"); anchors.centerIn: parent; width: 15; height: 15 }
                            Rectangle { visible: parent.parent.now; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.brand }
                        }
                        Label {
                            x: 34; anchors.verticalCenter: parent.verticalCenter; text: modelData
                            color: parent.now ? root.brand : parent.past ? root.ink : root.muted
                            font.weight: parent.now ? Font.Bold : Font.Normal
                        }
                    }
                }
            }
        }
    }

    Component {
        id: failure
        Column {
            spacing: 20
            Label { width: parent.width; color: "#991b32"; text: Setup.error }
            Note { width: parent.width; text: "Confira a mídia de instalação e o disco de destino. Se a gravação já começou, o conteúdo do disco pode estar incompleto. Tentar novamente volta à seleção do disco." }
        }
    }
    Component {
        id: complete
        Column {
            spacing: 20
            Choice {
                selected: true; enabled: false; name: "Instalação concluída"; symbol: "drive-dark"
                detail: root.disk.path || ""; value: Setup.capacity(Setup.size)
            }
            Note { width: parent.width; text: "Reinicie o computador. Quando a tela apagar, retire o pendrive de instalação e inicie pelo disco instalado." }
            Note { width: parent.width; text: "No primeiro acesso, escolha seu idioma e teclado e personalize seu perfil." }
            Label { width: parent.width; color: "#991b32"; text: Setup.error }
        }
    }
    Component {
        id: language
        Column {
            spacing: root.compact ? 11 : 18
            Note {
                width: parent.width
                text: root.tr2("Escolha o idioma deste assistente e o formato regional de datas e números.",
                               "Choose a language for setup and a regional format for dates and numbers.")
            }
            Choice {
                objectName: "pt"; name: "Português (Brasil)"; detail: "31/12/2026   ·   1.234,56"; symbol: "globe-dark"
                selected: root.localeCode === "pt_BR.UTF-8"
                onPressedByUser: root.localeCode = "pt_BR.UTF-8"
            }
            Choice {
                objectName: "en"; name: "English (United States)"; detail: "12/31/2026   ·   1,234.56"; symbol: "globe-dark"
                selected: root.localeCode === "en_US.UTF-8"
                onPressedByUser: root.localeCode = "en_US.UTF-8"
            }
            Note { width: parent.width; text: root.tr2("Alguns aplicativos usam apenas português.", "Some apps are available only in Portuguese.") }
        }
    }
    Component {
        id: keyboard
        Column {
            spacing: root.compact ? 11 : 18
            Note { width: parent.width; text: root.tr2("Procure a tecla Ç à direita da letra L. Se ela estiver lá, escolha ABNT2.",
                                                         "Look for a Ç key to the right of L. If you see one, choose ABNT2.") }
            Choice {
                objectName: "br"; name: root.tr2("Português do Brasil", "Brazilian Portuguese"); detail: "ABNT2"; value: "L   Ç   ~"
                selected: root.keymap === "br"; onPressedByUser: root.keymap = "br"
            }
            Choice {
                objectName: "us"; name: root.tr2("Inglês dos Estados Unidos", "English (United States)"); detail: "US"; value: "L   ;   '"
                selected: root.keymap === "us"; onPressedByUser: root.keymap = "us"
            }
            Note { width: parent.width; text: root.tr2("O layout será aplicado ao salvar o perfil.", "The layout will apply when you save your profile.") }
        }
    }
    Component {
        id: profile
        Column {
            spacing: root.compact ? 7 : 12
            Label { font.weight: Font.DemiBold; text: root.tr2("Como podemos chamar você?", "What should we call you?") }
            Field {
                hint: root.tr2("Seu nome de exibição", "Your display name")
                input.objectName: "displayName"; input.text: root.displayName
                input.onTextEdited: { root.displayName = input.text; root.savingError = "" }
            }
            Note {
                width: parent.width
                color: root.savingError || (root.displayName && !Setup.validName(root.displayName)) ? "#991b32" : root.muted
                text: root.savingError || (root.displayName && !Setup.validName(root.displayName)
                    ? root.tr2("Use letras ou números. Evite símbolos especiais.", "Use letters or numbers. Avoid special symbols.")
                    : root.tr2("Esse nome aparece no menu Iniciar da conta local.", "This name appears in the Start menu of your local account."))
            }
            Label { font.weight: Font.DemiBold; text: root.tr2("Plano de fundo", "Wallpaper") }
            Row {
                width: parent.width; spacing: 12
                Repeater {
                    model: ["laguna", "horizonte", "aurora"]
                    delegate: Tap {
                        required property string modelData
                        objectName: modelData; width: (parent.width - 24) / 3
                        height: root.compact ? 72 : Math.min(118, width * .58); radius: 12
                        description: modelData
                        color: root.wallpaper === modelData ? root.brand : over ? "#92baf1" : root.line
                        Accessible.role: Accessible.RadioButton; Accessible.checked: root.wallpaper === modelData
                        onPressedByUser: root.wallpaper = modelData
                        Image {
                            anchors.fill: parent; anchors.margins: 4; clip: true
                            source: root.scenery(modelData); fillMode: Image.PreserveAspectCrop
                        }
                        Rectangle {
                            visible: root.wallpaper === modelData; x: parent.width - 37; y: 10
                            width: 26; height: 26; radius: 13; color: root.brand
                            Image { width: 18; height: 18; source: root.art("check"); anchors.centerIn: parent }
                        }
                    }
                }
            }
            Label { font.weight: Font.DemiBold; text: root.tr2("Aparência", "Appearance") }
            Row {
                width: parent.width; spacing: 12
                Choice {
                    objectName: "dark"; width: (parent.width - 12) / 2; height: root.compact ? 43 : 54
                    name: root.tr2("Escura", "Dark"); symbol: "moon-dark"
                    selected: !root.lightMode; onPressedByUser: root.lightMode = false
                }
                Choice {
                    objectName: "light"; width: (parent.width - 12) / 2; height: root.compact ? 43 : 54
                    name: root.tr2("Clara", "Light"); symbol: "sun-dark"
                    selected: root.lightMode; onPressedByUser: root.lightMode = true
                }
            }
        }
    }
    Component {
        id: ready
        Column {
            spacing: 19
            Image { width: parent.width; height: root.compact ? 96 : 175; clip: true
                fillMode: Image.PreserveAspectCrop; source: root.scenery(root.wallpaper) }
            Label {
                width: parent.width; font.pixelSize: 22; font.bold: true; wrapMode: Text.Wrap
                text: root.tr2("Tudo pronto, ", "All set, ") + root.displayName.trim() + "!"
            }
            Note {
                width: parent.width
                text: root.tr2("Seu perfil foi salvo. O teclado e o formato regional já estão configurados.",
                               "Your profile has been saved. Your keyboard layout and regional format are set.")
            }
        }
    }
}
