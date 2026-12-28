import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ApplicationWindow {
    id: root
    required property var controller
    required property var view
    property bool redrawing: false
    property QtObject recordingShortcut: null
    onRecordingShortcutChanged: controller.recording(!!recordingShortcut)
    readonly property Item questionBody: overlay.item?.contentItem ?? null

    title: view.title
    objectName: view.surface
    minimumWidth: Kirigami.Units.gridUnit * 23
    minimumHeight: Kirigami.Units.gridUnit * 16
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true

    // Extents in the model use the same logical pixels as a Qt window.
    // Constrain the initial size only. Maximizing is a temporary state.
    property size normal: Qt.size(0, 0)
    property size lastTold: Qt.size(0, 0)
    function restoreSize() {
        const room = 2 * Kirigami.Units.gridUnit
        const maxWidth = Math.min(Screen.width, Screen.desktopAvailableWidth) - room
        const maxHeight = Math.min(Screen.height, Screen.desktopAvailableHeight) - room
        width = Math.max(minimumWidth, Math.min(view.extent?.width || width, maxWidth))
        height = Math.max(minimumHeight, Math.min(view.extent?.height || height, maxHeight))
        lastTold = normal = Qt.size(width, height)
    }
    function noteSize() {
        if (visibility === Window.Windowed && width > 0 && height > 0)
            normal = Qt.size(width, height)
    }
    function tellSize() {
        noteSize()
        if (normal.width <= 0)
            return
        // At fractional scale X11 can give the window back one logical
        // pixel smaller after mapping. Do not write that rounding back.
        const slack = Qt.platform.pluginName === "xcb"
            && !Number.isInteger(Screen.devicePixelRatio) ? 1 : 0
        const w = Math.abs(normal.width - lastTold.width) > slack ? normal.width : lastTold.width
        const h = Math.abs(normal.height - lastTold.height) > slack ? normal.height : lastTold.height
        if (w !== lastTold.width || h !== lastTold.height) {
            lastTold = Qt.size(w, h)
            controller.resized(view.ticket, w, h)
        }
    }
    onWidthChanged: Qt.callLater(noteSize)
    onHeightChanged: Qt.callLater(noteSize)
    onActiveChanged: if (!active) tellSize()

    function held() {
        const flags = controller.modifiers()
        return {
            ctrl: !!(flags & Qt.ControlModifier),
            alt: !!(flags & Qt.AltModifier),
            shift: !!(flags & Qt.ShiftModifier),
            meta: !!(flags & Qt.MetaModifier)
        }
    }
    function submit(action, key, value) {
        if (action === "press" && value === undefined)
            value = held()
        if (!redrawing)
            controller.respond(JSON.stringify({ticket: view.ticket, action: action, key: key, value: value}))
    }
    function locate(parent, name) {
        if (!parent || !parent.visible)
            return null
        if (parent.objectName === name)
            return parent
        for (const child of parent.children) {
            const found = locate(child, name)
            if (found)
                return found
        }
        return null
    }
    onClosing: function(event) {
        event.accepted = false
        submit("close")
    }
    Shortcut {
        sequence: "Escape"
        enabled: !root.view.dialog && !root.recordingShortcut
        onActivated: root.submit("close")
    }

    footer: QQC2.DialogButtonBox {
        visible: root.view.buttons.length > 0
        Repeater {
            model: root.view.buttons
            delegate: ActionButton {
                required property var modelData
                actionData: modelData
                window: root
            }
        }
    }

    Loader {
        id: overlay
        active: !!root.view.dialog
        sourceComponent: root.view.dialog?.purpose === "app" ? applications
            : root.view.dialog?.kind === "file" ? files : question
    }
    Component {
        id: question
        Question { window: root }
    }
    Component {
        id: applications
        Applications { window: root }
    }
    Component {
        id: files
        FilePanel { window: root }
    }
}
