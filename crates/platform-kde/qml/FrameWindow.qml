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
    readonly property Item questionBody: overlay.item?.contentItem ?? null

    title: view.title
    objectName: view.surface
    minimumWidth: Kirigami.Units.gridUnit * 23
    minimumHeight: Kirigami.Units.gridUnit * 16
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true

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
