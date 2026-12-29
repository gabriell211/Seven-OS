import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    title: "Jogos"
    visible: true
    width: 780; height: 554
    minimumWidth: 460; minimumHeight: 322
    readonly property bool light: SevenSystem.lightTheme
    readonly property color ink: light ? "#12213a" : "#f4f7ff"
    readonly property color muted: light ? "#536785" : "#afc1dd"
    readonly property color surface: light ? "#ffffff" : "#192640"
    readonly property color accent: SevenSystem.accent
    readonly property bool compact: width < 600 || height < 420
    readonly property int gap: compact ? 14 : 24
    readonly property string query: normalize(search.text)
    readonly property var results: query.length
        ? Steam.games.filter(game => normalize(game.name).includes(query)) : Steam.games
    property string starting: ""
    property string errorText: ""
    property bool loaded: false
    property string libraryError: ""
    color: light ? "#eff4fc" : "#0f172b"

    function normalize(value) {
        return value.trim().toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
    }
    function play(game) {
        if (!game || starting) return
        errorText = ""
        starting = game.id
        reset.start()
        Steam.play(game.id)
    }

    Component.onCompleted: Steam.refreshGames()
    onActiveChanged: if (active) Steam.refreshGames()
    Timer {
        interval: 12000; repeat: true
        running: root.visible && root.visibility !== Window.Minimized
        onTriggered: Steam.refreshGames()
    }
    Timer { id: reset; interval: 2000; onTriggered: root.starting = "" }
    Timer { id: dismiss; interval: 8000; onTriggered: root.errorText = "" }
    Connections {
        target: Steam
        function onGamesChanged() {
            root.libraryError = ""
            root.loaded = true
            if (!Steam.games.length) search.clear()
        }
        function onGamesFailed(reason) { root.loaded = true; root.libraryError = reason }
        function onPlayFailed(reason) {
            root.starting = ""
            root.loaded = true
            root.errorText = reason
            dismiss.restart()
        }
    }
    Shortcut {
        sequence: "Ctrl+F"; enabled: search.visible
        onActivated: { search.forceActiveFocus(); search.selectAll() }
    }

    component LabelText: Text {
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: root.ink
        font.pixelSize: 15
    }
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.gap
        spacing: root.compact ? 12 : 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Image {
                source: "qrc:/seven/icons/seven-games.svg"
                sourceSize: Qt.size(112,112)
                Layout.preferredWidth: root.compact ? 38 : 48
                Layout.preferredHeight: Layout.preferredWidth
            }
            ColumnLayout {
                spacing: 1
                LabelText {
                    text: "Jogos"
                    font.pixelSize: root.compact ? 22 : 27
                    font.weight: Font.Bold
                }
                LabelText {
                    objectName: "libraryCount"
                    text: !Steam.games.length ? "Steam"
                        : Steam.games.length === 1 ? "Steam  ·  1 instalado"
                        : "Steam  ·  " + Steam.games.length + " instalados"
                    font.pixelSize: 14
                    color: root.muted
                }
            }
            Item { Layout.fillWidth: true }
            TextField {
                id: search
                objectName: "gameSearch"
                Layout.preferredWidth: Math.min(302, root.width * 0.45)
                Layout.preferredHeight: 42
                visible: Steam.games.length > 0
                color: root.ink
                placeholderTextColor: root.muted
                placeholderText: "Buscar jogo"
                Accessible.name: "Buscar jogo instalado"
                selectByMouse: true
                leftPadding: 40; rightPadding: 34
                font.pixelSize: 15
                maximumLength: 160
                onTextChanged: { library.currentIndex = 0; library.positionViewAtBeginning() }
                onAccepted: if (root.results.length) root.play(root.results[0])
                Keys.onEscapePressed: clear()
                Keys.onDownPressed: if (library.count) library.forceActiveFocus()
                background: Rectangle {
                    color: root.surface
                    radius: 12
                    border.color: search.activeFocus ? root.accent : Qt.alpha(root.ink, 0.11)
                }
                Image {
                    anchors.left: parent.left; anchors.leftMargin: 13
                    anchors.verticalCenter: parent.verticalCenter
                    width: 18; height: 18
                    source: root.light ? "qrc:/seven/icons/search-dark.svg" : "qrc:/seven/icons/search.svg"
                }
                AbstractButton {
                    visible: !!search.text
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                    width: 36; height: 36
                    Accessible.name: "Limpar busca"
                    contentItem: LabelText {
                        text: "×"; font.pixelSize: 21
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    onClicked: { search.clear(); search.forceActiveFocus() }
                }
            }
        }
        LabelText {
            visible: !!text
            Layout.fillWidth: true
            text: root.errorText || root.libraryError
            wrapMode: Text.WordWrap
            color: root.light ? "#9b331f" : "#ffcb89"
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 8
                visible: root.loaded && !library.count && !root.errorText && !root.libraryError
                LabelText {
                    objectName: "emptyLibrary"
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: 21; font.weight: Font.DemiBold
                    text: root.query ? "Nenhum resultado" : "Nenhum jogo instalado"
                }
                LabelText {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    color: root.muted; wrapMode: Text.WordWrap
                    text: root.query ? "Tente outro nome." : "Os jogos instalados pela Steam aparecerão aqui."
                }
            }
            ListView {
                id: library
                objectName: "installedGames"
                anchors.fill: parent
                clip: true; spacing: 8
                boundsBehavior: Flickable.StopAtBounds
                model: root.results
                focus: true
                keyNavigationWraps: true
                Keys.onReturnPressed: root.play(root.results[currentIndex])
                Keys.onEnterPressed: root.play(root.results[currentIndex])
                delegate: AbstractButton {
                    id: row
                    required property var modelData
                    required property int index
                    objectName: "game-" + modelData.id
                    width: library.width; height: root.compact ? 62 : 76
                    readonly property bool pending: root.starting === modelData.id
                    readonly property bool selected: activeFocus || (library.activeFocus && ListView.isCurrentItem)
                    Accessible.name: "Jogar " + modelData.name
                    hoverEnabled: true
                    padding: root.compact ? 10 : 14
                    onClicked: { library.currentIndex = index; root.play(modelData) }
                    background: Rectangle {
                        radius: 15
                        color: row.hovered ? Qt.tint(root.surface, Qt.alpha(root.accent, 0.08)) : root.surface
                        border.color: row.selected || row.hovered ? root.accent : Qt.alpha(root.ink, 0.07)
                    }
                    contentItem: RowLayout {
                        spacing: root.compact ? 12 : 16
                        Rectangle {
                            Layout.preferredHeight: root.compact ? 40 : 46
                            Layout.preferredWidth: Layout.preferredHeight
                            radius: 11
                            color: ["#3656a4","#007771","#7849af","#8e4a64","#345f85"][Number(row.modelData.id) % 5]
                            LabelText {
                                anchors.centerIn: parent
                                color: "#fff"; font.pixelSize: 20; font.bold: true
                                visible: artwork.status !== Image.Ready
                                text: Array.from(row.modelData.name)[0].toUpperCase()
                            }
                            Image {
                                id: artwork
                                anchors.fill: parent
                                asynchronous: true
                                sourceSize: Qt.size(96,96)
                                fillMode: Image.PreserveAspectFit
                                source: row.modelData.icon || ""
                            }
                        }
                        LabelText {
                            Layout.fillWidth: true
                            text: row.modelData.name
                            font.pixelSize: root.compact ? 16 : 18
                            font.weight: Font.DemiBold
                            ToolTip.visible: truncated && row.hovered
                            ToolTip.text: text.replace(/&/g, "&amp;").replace(/</g, "&lt;")
                            ToolTip.delay: 600
                        }
                        Rectangle {
                            implicitWidth: 106; implicitHeight: 36
                            radius: 11
                            color: row.pending ? Qt.alpha(root.ink, 0.09) : root.accent
                            opacity: row.down ? 0.75 : 1
                            Row {
                                anchors.centerIn: parent
                                spacing: 6
                                Image {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 16; height: 16
                                    visible: !row.pending
                                    source: "qrc:/seven/icons/play-dark.svg"
                                }
                                LabelText {
                                    text: row.pending ? "Abrindo…" : "Jogar"
                                    font.weight: Font.DemiBold
                                    color: row.pending ? root.ink : "#071932"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
