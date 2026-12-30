import QtQuick
import QtQuick.Controls

FocusScope {
    id: desk
    focus: true
    readonly property bool light: SevenSystem.lightTheme
    readonly property color ink: light ? "#17273c" : "#f4f7ff"
    readonly property color muted: light ? "#52637a" : "#b7c5dd"
    readonly property color card: light ? "#e6edf6" : "#202e4a"
    readonly property color edge: light ? "#cedbea" : "#374965"
    readonly property color accent: SevenSystem.accent
    readonly property bool compact: width < 1020 || height < 700
    readonly property int gap: compact ? 8 : 14
    readonly property int floorY: bar.y - gap
    readonly property var locale: Qt.locale(SevenSystem.regionalLocale)
    readonly property var catalog: ({
        "seven-guard": ["Seven Guard", "central de segurança antivírus vírus malware quarentena verificação restaurar arquivos firewall rede privacidade proteção bloquear endereço ip"],
        "seven-games": ["Jogos", "steam valve proton jogos games biblioteca"],
        "seven-files": ["Arquivos", "pastas documentos pessoal downloads"],
        "seven-settings": ["Configurações", "ajustes personalizar sistema rede som wifi aparência"],
        "seven-store": ["Loja", "aplicativos programas windows wine"],
        "seven-monitor": ["Monitor", "memória cpu recursos desempenho disco"],
        "seven-mail": ["Seven Mail", "email e-mail correio mensagens caixa de entrada imap smtp"],
        "seven-browser": ["Seven Browser", "internet navegador web"],
        "seven-terminal": ["Terminal", "console comandos shell"]
    })
    property date now: new Date()
    property string panel: ""
    property var activeFrame: null
    // A transient dialog belongs to its fullscreen parent. An unrelated
    // foreground app (Alt+Tab) still needs its own taskbar.
    readonly property bool fullscreenActive: {
        let frame = activeFrame
        for (let depth = 0; frame && depth < frames.count; ++depth) {
            if (frame.minimized || !frame.taskVisible) break
            if (frame.fullscreen) return true
            const owner = frame.toplevel && frame.toplevel.parentToplevel
            if (!owner) break
            frame = null
            for (let i = 0; i < frames.count; ++i) {
                const candidate = frames.itemAt(i)
                if (candidate && candidate.toplevel === owner) {
                    frame = candidate
                    break
                }
            }
        }
        return false
    }
    property int stacking: 0
    property int revision: 0
    property bool showingDesktop: false
    readonly property bool iconFocused: desktopIcons.activeFocus
    readonly property bool desktopFocused: wallpaperPointer.activeFocus || iconFocused
    property string powerAction: ""
    property string message: ""
    readonly property var dockItems: {
        let revisionNumber = revision
        let apps = SevenSystem.pinnedApps.map(key => ({key:key, frame:null}))
        for (let i = 0; i < frames.count; ++i) {
            let item = frames.itemAt(i)
            if (!item || !item.taskVisible) continue
            let entry = apps.find(a => a.key === item.appKey && !a.frame)
            if (entry) entry.frame = item
            else apps.push({key:item.appKey, frame:item})
        }
        return apps
    }

    function glyph(name) { return "qrc:/seven/icons/" + name + (light ? "-dark" : "") + ".svg" }
    function icon(key) {
        if (String(key).startsWith("store:")) {
            const artwork = typeof SevenIcons === "undefined" ? "" : SevenIcons.applicationIcon(key.slice(6))
            return artwork || "qrc:/seven/icons/seven-store.svg"
        }
        const name = catalog[key] || key === "seven-setup" ? key : String(key).startsWith("android:") ? "seven-android" : "seven"
        return "qrc:/seven/icons/" + name + ".svg"
    }
    function label(key) {
        if (key === "seven-setup") return SevenSystem.liveSession ? "Instalar Seven OS" : "Boas-vindas"
        if (String(key).startsWith("android:")) return SevenSystem.androidApps()[key] || "Aplicativo"
        return catalog[key] ? catalog[key][0] : "Aplicativo"
    }
    function titleCase(name) { return name.charAt(0).toUpperCase() + name.slice(1) }
    function togglePin(key) {
        if (!catalog[key]) return
        const pins = SevenSystem.pinnedApps.slice()
        const at = pins.indexOf(key)
        if (at >= 0) pins.splice(at, 1)
        else pins.push(key)
        SevenSystem.pinnedApps = pins
    }
    function toggle(name) { panel = panel === name ? "" : name }
    function launch(key) {
        if (key === "seven-setup" || key === "seven-games") {
            for (let i = 0; i < frames.count; ++i) {
                const frame = frames.itemAt(i)
                if (frame && frame.appKey === key) {
                    activate(frame)
                    return
                }
            }
            if (key === "seven-setup" && !SevenSystem.liveSession) return
        }
        if (SevenSystem.launch(key)) panel = ""
    }
    function addWindow(surface) {
        windows.append({ client: surface })
    }
    function activate(frame) {
        panel = ""
        showingDesktop = false
        activeFrame = frame
        frame.minimized = false
        frame.z = ++stacking
        frame.focusClient()
    }
    function nextVisible(except) {
        let next = null
        for (let i = 0; i < frames.count; ++i) {
            let frame = frames.itemAt(i)
            if (frame && frame.taskVisible && frame !== except && !frame.minimized && (!next || frame.z > next.z)) next = frame
        }
        activeFrame = next
        if (!panel && next) next.focusClient()
        else if (!panel) desk.forceActiveFocus()
    }
    function minimize(frame) {
        frame.minimized = true
        if (frame === activeFrame) nextVisible(frame)
    }
    function cycle() {
        if (!frames.count) return
        const current = activeFrame ? activeFrame.index : -1
        for (let step = 1; step <= frames.count; ++step) {
            const candidate = frames.itemAt((current + step) % frames.count)
            if (candidate && candidate.taskVisible) {
                activate(candidate)
                break
            }
        }
    }
    function showDesktop() {
        panel = ""
        for (let i = 0; i < frames.count; ++i) {
            let frame = frames.itemAt(i)
            if (!showingDesktop) {
                frame.wasVisible = !frame.minimized
                frame.minimized = true
            } else if (frame.wasVisible) frame.minimized = false
        }
        showingDesktop = !showingDesktop
        nextVisible(null)
    }
    function appMenu(key, frame, x, y = -1) {
        appActions.key = key
        appActions.frame = frame
        appActions.origin = Qt.point(x, y)
        panel = "application"
    }
    function fileMenu(item, x, y) { fileMenuLayer.openAt(item, x, y) }
    function changeWallpaper() {
        const choices = ["aura", "laguna", "horizonte", "aurora"]
        SevenSystem.wallpaper = choices[(choices.indexOf(SevenSystem.wallpaper) + 1) % choices.length]
    }

    onPanelChanged: {
        if (panel === "start") start.begin()
        else if (panel) wallpaperPointer.forceActiveFocus()
        else if (activeFrame) activeFrame.focusClient()
        else wallpaperPointer.forceActiveFocus()
        if (panel === "controls") {
            SevenSystem.refreshDevices()
            SevenSystem.refreshMetrics()
        }
        if (panel === "calendar") calendar.offset = 0
    }
    Keys.onEscapePressed: panel = ""
    Shortcut { sequence: "Ctrl+Esc"; onActivated: desk.toggle("start") }
    Shortcut { sequence: "Alt+Space"; onActivated: desk.toggle("start") }
    Shortcut { sequence: "Ctrl+Alt+B"; onActivated: SevenSystem.openBrowser("", true) }
    Shortcut { sequence: "Meta+Shift+B"; onActivated: SevenSystem.openPrivateBrowser() }
    Shortcut { sequence: "Meta+D"; onActivated: desk.showDesktop() }
    // Keep F11 itself for the app, including web video and games.
    Shortcut {
        sequence: "Meta+F11"
        autoRepeat: false
        enabled: !desk.panel && !!desk.activeFrame && desk.activeFrame.taskVisible
        onActivated: desk.activeFrame.fullscreen = !desk.activeFrame.fullscreen
    }
    Shortcut { sequence: "Meta+G"; onActivated: desk.launch("seven-games") }
    Shortcut { sequence: "Meta+E"; onActivated: desk.launch("seven-files") }
    Shortcut { sequence: "Meta+I"; onActivated: desk.launch("seven-settings") }
    Shortcut { sequence: "Meta+A"; onActivated: desk.toggle("controls") }
    Shortcut { sequence: "Alt+Tab"; enabled: frames.count > 0; onActivated: desk.cycle() }
    Shortcut {
        sequence: "Alt+F4"
        enabled: !!desk.activeFrame || desk.panel !== ""
        onActivated: {
            if (desk.panel) desk.panel = ""
            else if (desk.activeFrame) desk.activeFrame.closeWindow()
        }
    }
    Connections {
        target: SevenSystem
        function onAndroidScanProgress(stage) { apkNotice.advance(stage) }
        function onAndroidMessage(message) {
            apkNotice.dismiss()
            desk.message = message
            noticeTimer.restart()
        }
        function onDesktopError(message) {
            desk.message = message
            noticeTimer.restart()
        }
        function onOperationFailed(reason) {
            desk.message = reason
            noticeTimer.restart()
        }
        function onGuardAlert(kind) {
            guardNotice.kind = kind
            guardTimer.restart()
        }
    }
    Timer { interval: 1000; running: true; repeat: true; onTriggered: desk.now = new Date() }
    Timer { interval: 2000; running: desk.panel === "controls"; repeat: true; onTriggered: SevenSystem.refreshMetrics() }

    Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        source: "qrc:/seven/wallpapers/" + SevenSystem.wallpaper + (SevenSystem.wallpaper === "aurora" ? ".svg" : ".jpg")
        asynchronous: true
        cache: false
    }
    MouseArea {
        id: wallpaperPointer
        anchors.fill: parent
        focus: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: mouse => {
            forceActiveFocus()
            if (mouse.button === Qt.RightButton) context.openAt(mouse.x, mouse.y)
        }
    }

    Column {
        id: timeBlock
        x: desk.compact ? 30 : 64
        y: desk.compact ? 25 : 54
        visible: SevenSystem.showClock
        opacity: desk.activeFrame && desk.activeFrame.x < x + width + 18
                 && desk.activeFrame.y < y + height + 12 ? 0 : 1
        enabled: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 120 } }
        spacing: -5
        Row {
            leftPadding: 5
            spacing: 8
            Image {
                source: desk.icon("seven")
                sourceSize: Qt.size(64,64)
                width: 24; height: 24
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: 13
                font.letterSpacing: 3
                font.weight: Font.DemiBold
                color: "#ddf5ff"
                text: SevenSystem.liveSession ? "SEVEN  /  LIVE" : "SEVEN OS"
            }
        }
        Text {
            text: desk.locale.toString(desk.now, SevenSystem.regionalLocale === "en_US" ? "h:mm AP" : "HH:mm")
            color: "white"
            font.pixelSize: desk.compact ? 68 : 98
            font.weight: Font.Light
            font.letterSpacing: -4
            style: Text.Raised
            styleColor: "#60071626"
        }
        Text {
            leftPadding: 3
            text: desk.titleCase(desk.locale.toString(desk.now,
                  SevenSystem.regionalLocale === "en_US" ? "dddd, MMMM d" : "dddd, d 'de' MMMM"))
            color: "#f2f8ff"
            font.pixelSize: desk.compact ? 15 : 18
            style: Text.Raised
            styleColor: "#90071525"
        }
        TapHandler { onTapped: desk.toggle("calendar") }
    }

    DesktopIcons {
        id: desktopIcons
        objectName: "desktopIcons"
        host: desk
        width: desk.width
        height: desk.floorY
        clockBottom: timeBlock.visible ? timeBlock.y + timeBlock.height + 16 : desk.gap
        clockRight: timeBlock.visible ? timeBlock.x + timeBlock.width + 16 : 0
    }

    ListModel { id: windows }
    Item {
        id: windowLayer
        width: parent.width
        height: desk.floorY
        Repeater {
            id: frames
            model: windows
            delegate: WindowFrame {
                host: desk
                onTaskVisibleChanged: {
                    if (taskVisible && !minimized) desk.activate(this)
                    else if (!taskVisible && desk.activeFrame === this) desk.nextVisible(this)
                }
                onDestroyedByClient: {
                    if (desk.activeFrame === this) desk.nextVisible(this)
                    if (index >= 0 && index < windows.count) windows.remove(index)
                }
            }
            onItemAdded: (i, frame) => { desk.revision++; if (frame.taskVisible) desk.activate(frame) }
            onItemRemoved: desk.revision++
        }
    }
    MouseArea {
        anchors.fill: parent
        visible: !!desk.panel
        acceptedButtons: Qt.AllButtons
        onPressed: mouse => {
            // A second right click can target the exposed wallpaper or another
            // shortcut. Never send this dismissing click into a client window.
            if (mouse.button === Qt.RightButton && !windowLayer.childAt(mouse.x, mouse.y))
                mouse.accepted = false
            else desk.panel = ""
        }
    }
    Taskbar {
        id: bar
        objectName: "taskbar"
        host: desk
        x: desk.gap
        y: desk.height - height - desk.gap
        width: desk.width - 2 * x
    }
    StartMenu {
        id: start
        objectName: "startMenu"
        host: desk
        x: Math.round((desk.width - width) / 2)
        y: desk.floorY - height
        opacity: desk.panel === "start" ? 1 : 0
    }
    ControlCenter {
        host: desk
        x: desk.width - desk.gap - width
        y: desk.floorY - height
        opacity: desk.panel === "controls" ? 1 : 0
    }
    CalendarPanel {
        id: calendar
        host: desk
        x: desk.width - desk.gap - width
        y: desk.floorY - height
        opacity: desk.panel === "calendar" ? 1 : 0
    }
    DesktopMenu {
        id: appActions
        host: desk
        objectName: "applicationMenu"
        opened: desk.panel === "application"
        property string key
        property var frame: null
        readonly property bool pinned: SevenSystem.pinnedApps.includes(key)
        title: key ? desk.label(key) : frame ? frame.caption : ""
        artwork: (frame && frame.clientIcon) || desk.icon(key)
        MenuAction {
            objectName: "appOpen"
            glyph: appActions.frame ? "plus" : "play"
            text: appActions.key === "seven-games" ? "Abrir Jogos" : appActions.frame ? "Nova janela" : "Abrir"
            visible: !!appActions.key && appActions.key !== "seven-setup"
            onClicked: {
                if (appActions.key === "seven-browser" && appActions.frame) {
                    if (SevenSystem.openBrowser("", true)) desk.panel = ""
                } else desk.launch(appActions.key)
            }
        }
        MenuAction {
            objectName: "appPrivate"
            glyph: "moon"; text: "Janela privada"
            visible: appActions.key === "seven-browser"
            onClicked: if (SevenSystem.openPrivateBrowser()) desk.panel = ""
        }
        MenuAction {
            objectName: "appPin"
            glyph: "pin"
            text: appActions.pinned ? "Desafixar da barra" : "Fixar na barra"
            visible: !!desk.catalog[appActions.key] && appActions.key !== "seven-guard"
            onClicked: { desk.panel = ""; desk.togglePin(appActions.key) }
        }
        MenuAction {
            visible: !!appActions.frame
            glyph: appActions.frame && appActions.frame.minimized ? "restore" : "minus"
            text: appActions.frame && appActions.frame.minimized ? "Restaurar" : "Minimizar"
            onClicked: {
                desk.panel = ""
                if (appActions.frame.minimized) desk.activate(appActions.frame)
                else desk.minimize(appActions.frame)
            }
        }
        MenuAction {
            visible: !!appActions.frame && !appActions.frame.fullscreen
            glyph: appActions.frame && appActions.frame.maximized ? "restore" : "maximize"
            text: appActions.frame && appActions.frame.maximized ? "Restaurar tamanho" : "Maximizar"
            onClicked: {
                desk.activate(appActions.frame)
                appActions.frame.maximized = !appActions.frame.maximized
            }
        }
        MenuAction {
            objectName: "appToggleFrame"
            visible: !!appActions.frame && !appActions.frame.fullscreen
            glyph: "windows"
            text: appActions.frame && appActions.frame.clientFrame
                  ? "Mostrar moldura do Seven" : "Ocultar moldura do Seven"
            onClicked: {
                const window = appActions.frame
                if (!window) return
                window.frameOverride = window.clientFrame ? 1 : 0
                desk.activate(window)
            }
        }
        MenuAction {
            glyph: "close"; text: "Fechar janela"; danger: true
            visible: !!appActions.frame
            onClicked: { desk.panel = ""; if (appActions.frame) appActions.frame.closeWindow() }
        }
    }
    DesktopContext {
        id: context
        host: desk
        anchors.fill: parent
    }
    DesktopFileMenu {
        id: fileMenuLayer
        host: desk
        anchors.fill: parent
    }
    GlassPanel {
        width: Math.min(380, desk.width - 24)
        height: 208
        anchors.centerIn: parent
        opacity: desk.panel === "power" ? 1 : 0
        Column {
            width: parent.width - 44
            anchors.centerIn: parent
            spacing: 18
            Text {
                text: desk.powerAction ? desk.powerAction + " o computador?" : "Energia"
                color: desk.ink
                font.pixelSize: 21
                font.weight: Font.DemiBold
            }
            Row {
                visible: !desk.powerAction
                spacing: 10
                SidebarButton { text: "Reiniciar"; glyph: "restart"; width: 148; height: 46; onClicked: desk.powerAction = text }
                SidebarButton { text: "Desligar"; glyph: "power"; width: 148; height: 46; onClicked: desk.powerAction = text }
            }
            Text {
                visible: !!desk.powerAction
                width: parent.width
                wrapMode: Text.WordWrap
                color: desk.muted
                text: "Salve seus arquivos antes de continuar. Os aplicativos abertos serão encerrados."
                font.pixelSize: 14
            }
            Row {
                anchors.right: parent.right
                spacing: 10
                SidebarButton { text: "Cancelar"; onClicked: desk.panel = "" }
                SidebarButton {
                    visible: !!desk.powerAction
                    text: desk.powerAction
                    solid: true
                    enabled: !SevenSystem.powerPending
                    onClicked: {
                        desk.panel = ""
                        if (desk.powerAction === "Reiniciar") SevenSystem.reboot()
                        else SevenSystem.powerOff()
                    }
                }
            }
        }
    }
    GlassPanel {
        id: guardNotice
        objectName: "guardNotice"
        property string kind
        width: Math.min(358, desk.width - 2 * desk.gap)
        height: openGuard.y + openGuard.height + 13
        x: desk.width - width - desk.gap
        y: desk.floorY - height
        radius: 18
        opacity: guardTimer.running ? 1 : 0
        enabled: guardTimer.running
        Accessible.role: Accessible.AlertMessage
        Accessible.name: "Seven Guard. " + guardText.text
        Image {
            x: 15; y: 15; width: 32; height: width
            source: desk.icon("seven-guard")
            sourceSize: Qt.size(64, 64)
        }
        Text {
            x: 58; y: 13
            text: "Seven Guard"
            font.pixelSize: 15; font.weight: Font.DemiBold
            color: desk.ink
        }
        Text {
            id: guardText
            x: 58; y: 37
            width: parent.width - x - 20
            text: guardNotice.kind === "quarantine" ? "Arquivo isolado na quarentena."
                : guardNotice.kind === "blocked" ? "Ameaça detectada sem isolamento."
                : guardNotice.kind === "behavior" ? "Alterações em massa detectadas."
                : "A proteção requer atenção."
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            font.pixelSize: 14
            color: desk.muted
        }
        SidebarButton {
            id: openGuard
            x: 58; y: guardText.y + guardText.height + 12
            height: 31
            text: "Abrir Central"
            solid: true
            focusPolicy: Qt.TabFocus
            onClicked: {
                guardTimer.stop()
                desk.launch("seven-guard-center")
            }
        }
        SidebarButton {
            x: parent.width - width - 7; y: 4
            glyph: "close"; hint: "Fechar alerta do Seven Guard"
            iconSize: 15
            focusPolicy: Qt.TabFocus
            onClicked: guardTimer.stop()
        }
        Timer { id: guardTimer; interval: 11000 }
    }
    GlassPanel {
        id: desktopNotice
        objectName: "desktopNotice"
        width: Math.min(desk.width - 32, 470, feedback.implicitWidth + 48)
        height: feedback.implicitHeight + 28
        anchors.horizontalCenter: parent.horizontalCenter
        y: 20
        opacity: noticeTimer.running ? 1 : 0
        enabled: false
        Accessible.role: Accessible.AlertMessage
        Accessible.name: feedback.text
        Text {
            id: feedback
            objectName: "desktopNoticeText"
            anchors.centerIn: parent
            width: parent.width - 40
            text: desk.message
            textFormat: Text.PlainText
            color: desk.ink
            font.pixelSize: 14
            wrapMode: Text.Wrap
        }
        Timer { id: noticeTimer; interval: 3800 }
    }
    GlassPanel {
        id: apkNotice
        objectName: "apkScanNotice"
        property int stage: -1
        readonly property bool scanning: stage === 35
        readonly property color tint: desk.light ? "#007572" : "#7cebdd"
        readonly property string detail: stage <= 30 ? "Preparando arquivo"
                                         : stage === 85 ? "Identificando aplicativo" : "Seven Guard"
        width: Math.min(desk.width - 32, 294)
        height: 82
        radius: 22
        x: desk.width - width - 18
        y: desktopNotice.visible ? desktopNotice.y + desktopNotice.height + 12 : 20
        visible: stage >= 0 && y + height + 12 < (guardNotice.visible ? guardNotice.y : desk.floorY)
        enabled: false
        Accessible.role: Accessible.AlertMessage
        Accessible.name: apkTitle.text + " " + detail

        function dismiss() {
            stage = -1
            staleScan.stop()
            quickScan.stop()
        }
        function advance(value) {
            if (value === -1) {
                dismiss()
                return
            }
            if (value === 100) {
                staleScan.stop()
                if (quickScan.running) stage = 100
                else dismiss()
                return
            }
            if (stage < 0 || value === 0 || stage === 100) quickScan.restart()
            stage = value
            staleScan.restart()
        }
        // The minimum applies only to the notice. The application proceeds independently.
        Timer { id: quickScan; interval: 1450; onTriggered: if (apkNotice.stage === 100) apkNotice.dismiss() }
        Timer { id: staleScan; objectName: "apkScanTimeout"; interval: 150000; onTriggered: apkNotice.dismiss() }

        Item {
            x: 15
            anchors.verticalCenter: parent.verticalCenter
            width: 54; height: width
            Rectangle {
                anchors.fill: parent
                radius: width / 2
                color: Qt.alpha(apkNotice.tint, 0.08)
                border.width: 3
                border.color: Qt.alpha(apkNotice.tint, 0.17)
            }
            Canvas {
                id: ring
                objectName: "apkScanRing"
                anchors.fill: parent
                readonly property real sweep: apkNotice.scanning ? 2.2 : Math.max(0, apkNotice.stage) * Math.PI / 50
                onSweepChanged: requestPaint()
                onVisibleChanged: if (visible) requestPaint()
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.clearRect(0, 0, width, height)
                    const colors = ctx.createLinearGradient(0, 0, width, height)
                    colors.addColorStop(0, "#5880ff")
                    colors.addColorStop(1, "#22e3c5")
                    ctx.strokeStyle = colors
                    ctx.lineWidth = 3
                    ctx.lineCap = "round"
                    ctx.beginPath()
                    ctx.arc(width / 2, height / 2, width / 2 - 1.5, -Math.PI / 2, sweep - Math.PI / 2)
                    ctx.stroke()
                }
                RotationAnimation on rotation {
                    running: apkNotice.visible && apkNotice.scanning
                    from: 0; to: 360
                    duration: 1100; loops: Animation.Infinite
                    onRunningChanged: if (!running) ring.rotation = 0
                }
            }
            Image {
                anchors.centerIn: parent
                width: 30; height: width
                source: desk.icon("seven-guard")
                sourceSize: Qt.size(72, 72)
            }
        }
        Column {
            x: 84
            width: parent.width - x - 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            Text {
                id: apkTitle
                objectName: "apkScanTitle"
                width: parent.width
                text: apkNotice.stage === 100 ? "Verificação concluída" : "Verificando APK…"
                color: desk.ink
                font.pixelSize: 17; font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: apkNotice.detail
                color: apkNotice.tint
                font.pixelSize: 13; font.weight: Font.Medium
                elide: Text.ElideRight
            }
        }
    }
}
