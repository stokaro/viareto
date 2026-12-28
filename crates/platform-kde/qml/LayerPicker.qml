import QtQuick
import org.kde.layershell 1.0 as Layers

BrowserPicker {
    id: root
    layered: true
    property bool stopped: false
    property bool searching: false
    property bool placed: false
    property var covers: []
    property int pendingCovers: 0
    property var foundAt: null
    property var output: null
    property point offset: Qt.point(0, 0)
    property bool allowLeave: false
    property bool keepKeyboard: false

    Layers.Window.scope: "viareto-picker"
    Layers.Window.layer: Layers.Window.LayerOverlay
    Layers.Window.exclusionZone: -1
    Layers.Window.anchors: placed ? Layers.Window.AnchorTop | Layers.Window.AnchorLeft
        : Layers.Window.AnchorNone
    Layers.Window.margins.left: offset.x
    Layers.Window.margins.top: offset.y
    Layers.Window.keyboardInteractivity: quiet ? Layers.Window.KeyboardInteractivityNone
        : allowLeave ? Layers.Window.KeyboardInteractivityOnDemand
        : Layers.Window.KeyboardInteractivityExclusive

    // Ask for the keyboard only on a deliberate question. Keep it
    // exclusive only on a compositor that drops it on switching modes.
    onActiveChanged: {
        if (quiet || !visible || stopped || keepKeyboard)
            return
        if (active && !allowLeave) {
            leaving.restart()
            allowLeave = true
        } else if (!active && leaving.running) {
            keepKeyboard = true
            allowLeave = false
        }
    }
    Timer { id: leaving; interval: 100 }

    property Component cover: Component { FindPointer {} }
    Timer { id: limit; interval: 250; onTriggered: root.finishSearch() }
    Timer { id: afterDraw; interval: 40; onTriggered: root.finishSearch() }
    Timer { id: retry; interval: 120; onTriggered: root.present() }

    function present() {
        if (stopped || searching || visible)
            return
        const screens = Qt.application.screens.filter(s => s.width > 0 && s.height > 0)
        if (!screens.length) {
            retry.restart()
            return
        }
        searching = true
        foundAt = null
        output = screens[0]
        pendingCovers = screens.length
        limit.start()
        for (const screen of screens) {
            const item = cover.createObject(null, {owner: root, output: screen})
            if (item) {
                covers.push(item)
                item.show()
            }
        }
    }
    function drawn() {
        if (searching && --pendingCovers === 0)
            afterDraw.start()
    }
    function found(screen, position) {
        if (searching && !foundAt) {
            output = screen
            foundAt = {x:position.x, y:position.y}
            Qt.callLater(finishSearch)
        }
    }
    function clearCovers() {
        searching = false
        limit.stop()
        afterDraw.stop()
        for (const item of covers) {
            item.hide()
            item.destroy()
        }
        covers = []
    }
    function finishSearch() {
        if (!searching || stopped)
            return
        clearCovers()
        if (!output || !Qt.application.screens.includes(output)) {
            retry.restart()
            return
        }
        screen = output
        place({op:"begin", pointer:foundAt, size:{x:output.width, y:output.height}})
        position()
        show()
        if (!quiet)
            requestActivate()
    }
    function position() {
        if (!output || stopped || searching)
            return
        const corner = place({op:"corner", width:width, height:height, under:targetPoint()})
        placed = !!corner
        offset = corner ? Qt.point(corner.x, corner.y) : Qt.point(0, 0)
    }
    onWidthChanged: if (visible) Qt.callLater(position)
    onHeightChanged: if (visible) Qt.callLater(position)

    // The compositor closes a layer when its output disappears. Keep the
    // same question and text. A new surface can use another output.
    function relocate() {
        if (stopped || retry.running)
            return
        clearCovers()
        output = null
        hide()
        appeared = false
        allowLeave = false
        keepKeyboard = false
        retry.start()
    }
    onOutputClosed: relocate()
    Connections {
        target: Qt.application
        function onScreensChanged() {
            if (!root.stopped && root.visible && !Qt.application.screens.includes(root.output))
                root.relocate()
        }
    }
    onStopLooking: {
        stopped = true
        clearCovers()
        retry.stop()
    }
}
