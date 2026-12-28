import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ApplicationWindow {
    id: root
    required property var controller
    required property var view
    readonly property bool multiplePages: view.pages.length > 1
    property string target: ""
    property bool redrawing: false
    property QtObject recordingShortcut: null

    title: view.title
    objectName: view.surface
    width: Kirigami.Units.gridUnit * (multiplePages ? 49 : 38)
    height: Kirigami.Units.gridUnit * (view.surface === "welcome" ? 28 : 35)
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
    // A group of results stays in view if it fits. The first result
    // stays visible even when the last one would not fit.
    function showRows(keys, focus) {
        const area = page.flickable
        if (!area || keys.length === 0)
            return
        const first = locate(body, "row/" + keys[0])
        if (!first)
            return
        const at = item => item.mapToItem(area.contentItem, 0, 0).y
        const top = at(first)
        let bottom = top + first.height
        for (const key of keys.slice(1)) {
            const next = locate(body, "row/" + key)
            if (!next || at(next) + next.height - top > area.height)
                break
            bottom = at(next) + next.height
        }
        if (focus) {
            const input = locate(first, keys[0])
            if (input)
                input.forceActiveFocus(Qt.ShortcutFocusReason)
        }
        if (top < area.contentY || bottom > area.contentY + area.height) {
            area.contentY = Math.max(area.originY, Math.min(top, bottom - area.height))
            area.returnToBounds()
        }
    }

    // Only the platform's editing state lives here. The application
    // receives any characters typed while an earlier answer was in flight.
    function replace(next) {
        const old = view
        const samePage = old.page === next.page
        const active = activeFocusItem
        const key = active?.objectName ?? ""
        const editing = active?.editingKey === key && key.length > 0
        const text = editing ? active.text : ""
        const changed = editing && text !== active.requestedText
        const cursor = editing ? active.cursorPosition : 0
        const start = editing ? active.selectionStart : 0
        const end = editing ? active.selectionEnd : 0
        const y = page.flickable?.contentY ?? 0
        const sameDialog = old.dialog?.kind === next.dialog?.kind && old.dialog?.title === next.dialog?.title
        redrawing = true
        view = next
        redrawing = false
        if (samePage && sameDialog && key.length > 0) {
            const input = locate(overlay.item?.contentItem ?? body, key)
            if (input && input.enabled) {
                if (!input.activeFocus)
                    input.forceActiveFocus(Qt.OtherFocusReason)
                if (editing && input.editingKey === key && !input.readOnly
                        && (changed || text === input.requestedText)) {
                    const replay = input.requestedText !== text
                    redrawing = true
                    if (replay)
                        input.restore(text)
                    if (end > start)
                        input.select(cursor === start ? end : start, cursor)
                    else
                        input.cursorPosition = Math.min(cursor, input.length)
                    redrawing = false
                    if (replay)
                        submit("type", key, text)
                }
            }
        }
        Qt.callLater(function() {
            if (root.view.ticket !== next.ticket || !page.flickable)
                return
            const area = page.flickable
            if (!samePage) {
                area.contentY = area.originY
            } else if (Math.abs(area.contentY - y) > 1) {
                area.contentY = Math.min(y, area.originY + Math.max(0, area.contentHeight - area.height))
            }
            if (target.length > 0) {
                showRows([target], true)
                target = ""
            } else if (next.reveal && JSON.stringify(old.reveal) !== JSON.stringify(next.reveal)) {
                showRows(next.reveal.rows, false)
            }
        })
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
    Component.onCompleted: {
        if (multiplePages)
            globalDrawer = sidePanel.createObject(root)
        if (view.reveal)
            Qt.callLater(showRows, view.reveal.rows, false)
    }

    Component {
        id: sidePanel
        Kirigami.OverlayDrawer {
            id: navigation
            modal: root.width < Kirigami.Units.gridUnit * 38
            drawerOpen: !modal
            handleVisible: modal
            edge: Qt.LeftEdge
            width: Kirigami.Units.gridUnit * 12
            contentItem: ColumnLayout {
                Kirigami.SearchField {
                    id: search
                    objectName: "settingsSearch"
                    Layout.fillWidth: true
                    Layout.margins: Kirigami.Units.smallSpacing
                    visible: !!root.view.search
                    placeholderText: root.view.search?.label ?? ""
                    Accessible.name: placeholderText
                    autoAccept: false
                    function chooseFirst() {
                        if (results.matches.length)
                            results.go(results.matches[0])
                    }
                    Keys.onReturnPressed: chooseFirst()
                    Keys.onEnterPressed: chooseFirst()
                    Keys.onEscapePressed: text = ""
                    Keys.onDownPressed: results.forceActiveFocus(Qt.TabFocusReason)
                }
                ListView {
                    id: results
                    Layout.fillHeight: true
                    Layout.fillWidth: true
                    clip: true
                    readonly property bool looking: search.visible && search.text.trim().length > 0
                    readonly property var matches: looking ? JSON.parse(root.controller.find(root.view.ticket, search.text)) : []
                    model: looking ? matches : root.view.pages

                    function go(entry) {
                        if (navigation.modal)
                            navigation.close()
                        if (looking) {
                            const page = entry.page
                            const key = entry.key
                            search.clear()
                            if (page === root.view.page) {
                                root.showRows([key], true)
                            } else {
                                root.target = key
                                root.submit("press", page)
                            }
                        } else {
                            root.submit("press", entry.key)
                        }
                    }

                    delegate: QQC2.ItemDelegate {
                        required property var modelData
                        width: ListView.view.width
                        objectName: modelData.key
                        highlighted: modelData.key === root.view.page
                        text: modelData.label
                        icon.name: modelData.icon ?? ""
                        onClicked: results.go(modelData)
                        Keys.onReturnPressed: results.go(modelData)
                        Keys.onEnterPressed: results.go(modelData)
                        QQC2.ToolTip.text: modelData.heading ?? text
                        QQC2.ToolTip.visible: hovered && results.looking
                    }
                    QQC2.Label {
                        width: parent.width
                        visible: results.looking && !results.count
                        text: root.view.search?.empty ?? ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
                }
            }
        }
    }

    pageStack.initialPage: Kirigami.ScrollablePage {
        id: page
        title: root.view.heading
        Sections {
            id: body
            window: root
            sections: root.view.sections
        }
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
