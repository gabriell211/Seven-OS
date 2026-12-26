import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

Window {
    id: root
    width: 840
    height: 540
    minimumWidth: 590
    minimumHeight: 380
    visible: true
    title: "Monitor do Sistema"
    color: light ? "#f7f9fc" : "#101827"

    readonly property bool light: SevenSystem.lightTheme
    readonly property color ink: light ? "#172338" : "#f4f7ff"
    readonly property color muted: light ? "#51627b" : "#aabbd3"
    readonly property color line: light ? "#d9e1ed" : "#2c3b52"
    readonly property color surface: light ? "#ffffff" : "#192437"
    readonly property color accent: SevenSystem.accent
    readonly property bool compact: height < 465 || width < 680
    readonly property int margin: compact ? 13 : 22
    readonly property var resources: ["CPU", "Memória", "Armazenamento"]
    readonly property var headings: ["Uso de CPU", "Uso de memória", "Uso do armazenamento"]
    readonly property var meters: [cpu, memory, disk]
    readonly property var activeMeter: meters[selected]
    property int selected: 0
    property bool paused: false
    property var samples: []

    function icon(name) {
        return "qrc:/seven/icons/" + name + (light ? "-dark" : "") + ".svg"
    }
    function collect() {
        SevenSystem.refresh()
        const now = Date.now()
        const sample = [SevenSystem.cpuPercent, SevenSystem.memoryPercent, SevenSystem.diskPercent, now]
        samples = samples.filter(p => p[3] < now && now - p[3] <= 60000).concat([sample])
    }
    function toggle() {
        if (paused) samples = []
        paused = !paused
    }
    function choose(index) {
        selected = index
        activeMeter.forceActiveFocus(Qt.TabFocusReason)
    }

    Timer {
        interval: 1000
        running: !root.paused && root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: root.collect()
    }
    Shortcut { sequence: "Ctrl+1"; onActivated: root.choose(0) }
    Shortcut { sequence: "Ctrl+2"; onActivated: root.choose(1) }
    Shortcut { sequence: "Ctrl+3"; onActivated: root.choose(2) }
    Shortcut { sequence: "Ctrl+P"; onActivated: root.toggle() }

    component Caption: Text {
        color: root.ink
        font.family: "Cantarell"
        font.pixelSize: 14
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
    }

    component Meter: AbstractButton {
        id: meter
        required property int position
        required property string glyph
        required property string details
        required property color tint
        readonly property real value: root.samples.length ? root.samples[root.samples.length - 1][position] : 0
        readonly property bool active: root.selected === position
        readonly property color highlight: value >= 85 ? (root.light ? "#bd3146" : "#ff8492")
            : value >= 65 ? (root.light ? "#a15b05" : "#ffbd76") : tint
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        Layout.preferredHeight: root.compact ? 88 : 118
        text: root.resources[position]
        Accessible.name: text + ", " + Math.round(value) + "%, " + details
        hoverEnabled: true
        ToolTip.visible: hovered
        ToolTip.delay: 600
        ToolTip.text: details + "    ·    Ctrl+" + (position + 1)
        onClicked: root.selected = position
        Keys.onLeftPressed: root.choose((position + 2) % 3)
        Keys.onRightPressed: root.choose((position + 1) % 3)
        Keys.onReturnPressed: root.selected = position
        background: Rectangle {
            radius: 13
            color: meter.active || meter.hovered ? Qt.tint(root.surface, Qt.alpha(meter.tint, 0.09)) : root.surface
            border.color: meter.visualFocus ? root.ink : meter.active ? meter.tint : root.line
            border.width: meter.visualFocus ? 2 : 1
        }
        padding: root.compact ? 11 : 16
        contentItem: ColumnLayout {
            spacing: 3
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Image {
                    source: root.icon(meter.glyph)
                    sourceSize: Qt.size(40, 40)
                    Layout.preferredWidth: 18
                    Layout.preferredHeight: 18
                }
                Caption {
                    Layout.fillWidth: true
                    text: meter.text
                    font.pixelSize: root.compact ? 14 : 15
                    font.weight: Font.DemiBold
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 8
                Caption {
                    text: Math.round(meter.value) + "%"
                    font.pixelSize: root.compact ? 22 : 29
                    font.bold: true
                }
                Caption {
                    visible: root.width >= 815
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignRight
                    text: meter.details
                    color: root.muted
                    font.pixelSize: 12
                }
            }
            Rectangle {
                Layout.fillWidth: true
                height: 6
                radius: 3
                color: root.line
                Rectangle {
                    width: parent.width * meter.value / 100
                    height: parent.height
                    radius: 3
                    color: meter.highlight
                    Behavior on width { NumberAnimation { duration: 190 } }
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.margin
        spacing: root.compact ? 10 : 16
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Image {
                source: "qrc:/seven/icons/seven-monitor.svg"
                sourceSize: Qt.size(96, 96)
                Layout.preferredWidth: root.compact ? 36 : 44
                Layout.preferredHeight: Layout.preferredWidth
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Caption { text: root.title; font.pixelSize: root.compact ? 20 : 24; font.bold: true }
                Caption {
                    Layout.fillWidth: true
                    text: SevenSystem.hostname + "    ·    Ligado há " + SevenSystem.uptime
                    color: root.muted
                    font.pixelSize: 13
                }
            }
            AbstractButton {
                id: pause
                implicitWidth: 123
                implicitHeight: 36
                text: root.paused ? "Retomar" : "Pausar"
                hoverEnabled: true
                ToolTip.visible: hovered
                ToolTip.delay: 500
                ToolTip.text: text + " atualizações    ·    Ctrl+P"
                onClicked: root.toggle()
                background: Rectangle {
                    radius: 10
                    color: pause.hovered || root.paused ? Qt.tint(root.surface, Qt.alpha(root.accent, 0.14)) : root.surface
                    border.color: pause.visualFocus ? root.accent : root.line
                }
                contentItem: Item {
                    Row {
                        anchors.centerIn: parent
                        spacing: 8
                        Image {
                            anchors.verticalCenter: parent.verticalCenter
                            source: root.icon(root.paused ? "play" : "pause")
                            sourceSize: Qt.size(32, 32)
                            width: 16; height: 16
                        }
                        Caption { text: pause.text; font.weight: Font.DemiBold }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: root.compact ? 9 : 14
            Meter {
                id: cpu
                position: 0
                glyph: "cpu"
                tint: root.light ? Qt.darker(root.accent, 1.45) : root.accent
                details: SevenSystem.logicalProcessors > 0 ? SevenSystem.logicalProcessors + " CPUs lógicas" : SevenSystem.architecture
            }
            Meter {
                id: memory
                position: 1
                glyph: "memory"
                tint: root.light ? "#7351cd" : "#b49aff"
                details: SevenSystem.memoryUsage
            }
            Meter {
                id: disk
                position: 2
                glyph: "drive"
                tint: root.light ? "#326bc1" : "#77b6ff"
                details: SevenSystem.diskUsage
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14
            color: root.surface
            border.color: root.line
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: root.compact ? 12 : 18
                spacing: root.compact ? 4 : 9
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 9
                    Caption {
                        text: root.headings[root.selected]
                        font.pixelSize: root.compact ? 15 : 17
                        font.bold: true
                    }
                    Caption {
                        Layout.fillWidth: true
                        text: root.activeMeter.details
                        color: root.muted
                        font.pixelSize: 12
                    }
                    Rectangle {
                        width: 8; height: 8; radius: 4
                        color: root.paused ? root.muted : root.activeMeter.highlight
                    }
                    Caption {
                        text: root.paused ? "Pausado" : "Ao vivo"
                        color: root.muted
                        font.pixelSize: 13
                    }
                }
                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Repeater {
                        model: 5
                        delegate: RowLayout {
                            required property int index
                            y: 9 + (parent.height - 18) * index / 4 - height / 2
                            width: parent.width
                            spacing: 8
                            Caption {
                                Layout.preferredWidth: 36
                                horizontalAlignment: Text.AlignRight
                                text: (100 - index * 25) + "%"
                                color: root.muted
                                font.pixelSize: 11
                            }
                            Rectangle { Layout.fillWidth: true; height: 1; color: root.line }
                        }
                    }
                    Canvas {
                        id: chart
                        anchors.fill: parent
                        anchors.leftMargin: 44
                        anchors.topMargin: 4
                        anchors.bottomMargin: 4
                        readonly property var points: root.samples
                        readonly property color stroke: root.activeMeter.highlight
                        readonly property int series: root.selected
                        onPointsChanged: requestPaint()
                        onStrokeChanged: requestPaint()
                        onSeriesChanged: requestPaint()
                        onPaint: {
                            const ctx = getContext("2d")
                            ctx.clearRect(0, 0, width, height)
                            if (!points.length || width < 10 || height < 10) return
                            const first = points[0][3]
                            const span = points[points.length - 1][3] - first
                            let x = width - 5
                            let y = 5
                            ctx.beginPath()
                            for (const p of points) {
                                x = span ? 5 + (width - 10) * (p[3] - first) / span : width - 5
                                y = 5 + (height - 10) * (1 - p[series] / 100)
                                ctx.lineTo(x, y)
                            }
                            ctx.strokeStyle = stroke
                            ctx.lineWidth = 2.5
                            ctx.lineJoin = "round"
                            ctx.stroke()
                            ctx.lineTo(x, height - 5)
                            ctx.lineTo(5, height - 5)
                            ctx.closePath()
                            const fill = ctx.createLinearGradient(0, 0, 0, height)
                            fill.addColorStop(0, Qt.alpha(stroke, 0.38))
                            fill.addColorStop(1, Qt.alpha(stroke, 0.06))
                            ctx.fillStyle = fill
                            if (span) ctx.fill()
                            ctx.beginPath()
                            ctx.arc(x, y, 4, 0, Math.PI * 2)
                            ctx.fillStyle = stroke
                            ctx.fill()
                        }
                    }
                }
                RowLayout {
                    Layout.leftMargin: 44
                    Layout.fillWidth: true
                    Caption {
                        Layout.fillWidth: true
                        text: root.samples.length <= 1 ? "Primeira leitura" : Math.round(
                              (root.samples[root.samples.length - 1][3] - root.samples[0][3]) / 1000) + " s atrás"
                        color: root.muted
                        font.pixelSize: 12
                    }
                    Caption { text: root.paused ? "Última leitura" : "Agora"; color: root.muted; font.pixelSize: 12 }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 9
            Caption {
                Layout.maximumWidth: root.width * 0.32
                text: SevenSystem.osName
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Caption {
                Layout.fillWidth: true
                text: SevenSystem.kernel + "   ·   " + SevenSystem.architecture
                color: root.muted
                font.pixelSize: 12
                elide: Text.ElideMiddle
                ToolTip.visible: hostnameTip.hovered && truncated
                ToolTip.text: text
                HoverHandler { id: hostnameTip }
            }
            Image {
                source: root.icon("windows")
                sourceSize: Qt.size(36, 36)
                Layout.preferredWidth: 16
                Layout.preferredHeight: 16
            }
            Caption {
                text: SevenSystem.wineInstalled ? "Wine instalado" : "Wine indisponível"
                color: root.muted
                font.pixelSize: 12
            }
        }
    }
}
