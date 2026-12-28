import QtQuick
import QtQuick.Window
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// A picker has no corresponding desktop control. The entries, both
// fields, check boxes, actions and menus are ordinary Breeze controls.
QQC2.ApplicationWindow {
    id: root
    required property var controller
    required property var view
    property bool quiet: !!view.quiet
    property bool layered: false
    property var workArea: null
    property bool appeared: false
    signal outputClosed()
    signal stopLooking()
    property var mark: view.mark
    property bool redrawing: false
    property bool moved: false
    property var modifiers: ({})
    property var pending: null
    property bool answered: false
    property int lastCode: -1
    readonly property int unit: Kirigami.Units.gridUnit
    readonly property int pad: Kirigami.Units.largeSpacing
    readonly property int iconSide: [Kirigami.Units.iconSizes.medium,
        Kirigami.Units.iconSizes.large, Kirigami.Units.iconSizes.huge][view.size]
    readonly property int entryWidth: Math.max(unit * (view.names ? 5 : 4), iconSide + 2 * pad)
    readonly property int entryHeight: view.list ? Math.max(unit * 3, iconSide + pad)
        : iconSide + unit * (view.names ? 3 : 2) + pad
    readonly property int listingWidth: view.list ? width : Math.min(width, Math.max(1, view.room) * entryWidth)
    readonly property int columns: view.list ? 1 : Math.max(1, Math.floor(grid.width / entryWidth))
    readonly property int maxPickerHeight: Math.floor(((workArea?.y ?? Screen.desktopAvailableHeight) - 2*pad) / 2) + 3*unit
    readonly property int rows: Math.max(1, Math.ceil(view.room / columns))
    readonly property bool filtering: !!view.filter && (search.activeFocus || search.text.length > 0)
    readonly property bool hasSearch: !!view.filter && (view.filter.stays || filtering || mark.key === view.filter.key)
    readonly property string hint: {
        if (view.blocked)
            return view.line
        const held = view.held.find(item => modifiers[item.key])
        return held?.label ?? (quiet ? view.quiet : view.line) ?? ""
    }

    title: view.title
    objectName: view.surface
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        | (quiet && !layered ? Qt.WindowDoesNotAcceptFocus : 0)
    width: Math.min((workArea?.x ?? Screen.desktopAvailableWidth) - 2 * pad,
        Math.max(popover.visible ? popover.implicitWidth + 2 * pad : 0,
            unit * (view.list || view.waiting ? 24 : 21), view.list ? 0
            : Math.min(view.room, 8) * entryWidth + 2 * pad + unit))
    height: Math.min(maxPickerHeight, body.implicitHeight + (popover.visible ? popover.implicitHeight + pad : 0))
    color: Kirigami.Theme.backgroundColor
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true
    onClosing: function(event) {
        event.accepted = false
        if (layered)
            outputClosed()
        else
            dismiss()
    }
    onActiveChanged: if (!active) modifiers = ({})
    onFrameSwapped: {
        if (!appeared && visible) {
            appeared = true
            place({op: "shown"})
        }
    }

    function place(data) {
        data.kind = "place"
        return JSON.parse(controller.navigate(view.ticket, JSON.stringify(data)))
    }
    function present(token) {
        const description = controller.xPosition()
        const spot = description ? JSON.parse(description) : {}
        if (spot.size) {
            workArea = spot.size
            const output = Qt.application.screens[spot.index]
            if (output)
                screen = output
        }
        spot.op = "begin"
        place(spot)
        moveOnX()
        show()
        if (!quiet)
            controller.present(root, token)
    }
    function moveOnX() {
        if (!workArea)
            return
        const corner = place({op:"corner", width:width, height:height, under:targetPoint()})
        if (corner) {
            x = corner.x
            y = corner.y
        }
    }
    onWidthChanged: if (visible && workArea) Qt.callLater(moveOnX)
    onHeightChanged: if (visible && workArea) Qt.callLater(moveOnX)
    // Called at the window boundary before a button sees the press.
    function secondClick(x, y, interval, distance) {
        return place({op:"press", x:x, y:y, interval:interval, distance:distance})
    }
    function targetPoint() {
        if (quiet)
            return null
        grid.forceLayout()
        const index = view.entries.findIndex(entry => entry.key === mark.home)
        const cell = index < 0 ? null : grid.itemAtIndex(index)
        const p = cell ? cell.mapToItem(null, cell.width / 2, cell.height / 2)
                       : Qt.point(width / 2, height / 2)
        return {x:p.x, y:p.y}
    }

    function held(flags = controller.modifiers()) {
        return { ctrl: !!(flags & Qt.ControlModifier), alt: !!(flags & Qt.AltModifier),
            shift: !!(flags & Qt.ShiftModifier), meta: !!(flags & Qt.MetaModifier) }
    }
    function submit(action, key, value) {
        if (!redrawing && !answered)
            controller.respond(JSON.stringify({ticket: view.ticket, action: action, key: key, value: value}))
    }
    function wake() {
        if (quiet) {
            quiet = false
            requestActivate()
            go()
        }
    }
    function dismiss() {
        pending = null
        submit("close")
        answered = true
    }
    function toggle(item, checked) {
        wake()
        pending = null
        submit("toggle", item.key, checked)
    }
    function defer(key, keys, command, useHome = false) {
        pending = {key: key, held: keys, command: command, useHome: useHome,
            typed: search.text, edited: edit.text, link: view.link}
    }
    function action(key, keys = held()) {
        wake()
        pending = null
        if (key !== view.edit?.cancel && pendingText()) {
            defer(key, keys, true)
            return
        }
        const buttons = view.before.concat(view.after, view.waiting?.buttons ?? [])
        if (buttons.some(button => button.key === key && button.enabled))
            submit("press", key, keys)
    }
    function pendingText() {
        return (view.filter && view.filter.text !== search.text) || (view.edit && view.edit.text !== edit.text)
    }
    function choose(key, keys, useHome = false) {
        wake()
        if (answered)
            return
        if (pendingText()) {
            defer(key, keys, false, useHome)
            return
        }
        pending = null
        const target = useHome ? mark.home : key
        if (view.blocked || !target || !view.entries.some(e => e.key === target))
            return
        submit("press", target, keys)
        answered = true
    }

    function locate(parent, name) {
        if (!parent || !parent.visible || !name)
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
    function go() {
        if (quiet)
            return
        const i = view.entries.findIndex(entry => entry.key === mark.home)
        if (i >= 0)
            grid.positionViewAtIndex(i, GridView.Contain)
        if (mark.key === mark.home || !mark.key) {
            body.forceActiveFocus(Qt.ShortcutFocusReason)
            return
        }
        const item = locate(body, mark.key)
        if (item && !item.activeFocus) {
            item.forceActiveFocus(Qt.ShortcutFocusReason)
            if (item === edit)
                edit.cursorPosition = edit.text.length
        }
    }
    function navigate(kind, key = "", event = null) {
        const input = {kind: kind, columns: columns, key: key, text: event?.text ?? "",
            scan: event?.nativeScanCode ?? 0, held: held(event?.modifiers), typed: search.text}
        const reply = JSON.parse(controller.navigate(view.ticket, JSON.stringify(input)))
        if (reply?.mark) {
            mark = reply.mark
            if (reply.do === "focus")
                go()
        }
        return reply
    }
    function focused(key) {
        if (!redrawing && key && mark.key !== key)
            navigate("focus", key)
    }
    function fieldChanged(field) {
        if (!redrawing && field.activeFocus && field.objectName) {
            pending = null
            submit("type", field.objectName, field.text)
        }
    }
    function replace(next) {
        const old = view
        const current = edit.activeFocus ? edit : search.activeFocus ? search : null
        const editing = current && current.objectName === next.mark.key
        const text = editing ? current.text : ""
        const changed = editing && text !== current.requestedText
        const caret = editing ? current.cursorPosition : 0
        const start = editing ? current.selectionStart : 0
        const end = editing ? current.selectionEnd : 0
        const wakeUp = quiet && !next.quiet
        if (menu.visible)
            menu.dismiss()
        if (popover.visible && next.code?.turn !== old.code?.turn)
            popover.close()
        redrawing = true
        view = next
        mark = next.mark
        quiet = quiet && !!next.quiet
        answered = false
        const replay = changed && current.requestedText !== text
        if (editing && (replay || text === current.requestedText)) {
            if (replay)
                current.restore(text)
            if (start !== end)
                current.select(caret === start ? end : start, caret)
            else
                current.cursorPosition = caret
        }
        redrawing = false
        if (replay)
            submit("type", current.objectName, text)
        if (wakeUp)
            requestActivate()
        refresh()
    }
    function refresh() {
        const ticket = view.ticket
        Qt.callLater(function() {
            if (ticket !== root.view.ticket)
                return
            root.go()
            root.showCode()
            if (root.pending && !root.pendingText()) {
                const choice = root.pending
                root.pending = null
                if (choice.typed !== search.text || choice.edited !== edit.text
                        || (!root.view.edit && choice.link !== root.view.link))
                    return
                if (choice.command)
                    root.action(choice.key, choice.held)
                else
                    root.choose(choice.key, choice.held, choice.useHome)
            }
        })
    }
    Component.onCompleted: refresh()

    function menuFor(cell, entries) {
        if (answered)
            return
        wake()
        menu.entries = entries
        menu.popup(cell, 0, cell.height)
    }
    function showCode() {
        const code = view.code
        if (!code || code.turn === lastCode)
            return
        const button = locate(body, code.beside)
        if (!button)
            return
        lastCode = code.turn
        popover.target = button.mapToItem(root.contentItem, button.width / 2, button.height)
        popover.open()
    }
    // The global keyboard snapshot can still describe the previous
    // event. Apply the transition of the modifier we are handling.
    function heldDuring(event, down) {
        const flags = held(event.modifiers)
        switch (event.key) {
            case Qt.Key_Shift: flags.shift = down; break
            case Qt.Key_Meta: flags.meta = down; break
            case Qt.Key_Control: flags.ctrl = down; break
            case Qt.Key_Alt: flags.alt = down; break
        }
        return flags
    }
    function pressed(event) {
        if (quiet || answered) {
            event.accepted = true
            return
        }
        modifiers = heldDuring(event, true)
        const key = event.key
        const keys = held(event.modifiers)
        const field = edit.activeFocus || search.activeFocus
        event.accepted = true
        if (key === Qt.Key_Shift || key === Qt.Key_Meta || key === Qt.Key_Alt
                || key === Qt.Key_Control || key === Qt.Key_AltGr) {
            return
        }
        if (key === Qt.Key_Left || key === Qt.Key_Right || key === Qt.Key_Up || key === Qt.Key_Down
                || key === Qt.Key_Tab || key === Qt.Key_Backtab) {
            const step = key === Qt.Key_Left ? "left" : key === Qt.Key_Right ? "right"
                : key === Qt.Key_Up ? "up" : key === Qt.Key_Down ? "down"
                : key === Qt.Key_Backtab || keys.shift ? "previous" : "next"
            pending = null
            event.accepted = navigate(step, "", event)?.do !== "native"
            return
        }
        if (key === Qt.Key_Escape) {
            if (event.isAutoRepeat)
                return
            pending = null
            if (edit.activeFocus) {
                action(view.edit.cancel, keys)
            } else if (search.text.length > 0) {
                if (!search.activeFocus)
                    navigate("find")
                search.clear()
                navigate("home")
            } else {
                dismiss()
            }
            return
        }
        if (key === Qt.Key_Return || key === Qt.Key_Enter || (key === Qt.Key_Space && !field)) {
            if (event.isAutoRepeat)
                return
            const button = view.waiting?.buttons.find(b => b.key === mark.key)
            if (button) {
                if (button.enabled)
                    action(button.key, keys)
                return
            }
            if (key === Qt.Key_Space && mark.key !== mark.home) {
                const item = locate(body, mark.key)
                if (item?.dataItem)
                    toggle(item.dataItem, item.dataItem.on !== true)
                return
            }
            choose(null, keys, true)
            return
        }
        if (key === Qt.Key_Menu || (key === Qt.Key_F10 && keys.shift)) {
            const index = view.entries.findIndex(entry => entry.key === mark.home)
            if (index >= 0)
                grid.itemAtIndex(index)?.showMenu()
            return
        }
        const name = key === Qt.Key_Delete ? "Delete" : key === Qt.Key_Backspace ? "Backspace"
            : key >= 32 && key <= 0x10ffff ? String.fromCodePoint(key) : ""
        const reply = navigate("shortcut", name, event)
        if (!reply || reply.do === "skip" || (reply.do !== "native" && event.isAutoRepeat))
            return
        if (reply.do === "find") {
            navigate("find")
        } else if (reply.do === "choose") {
            if (reply.omitShift)
                keys.shift = false
            choose(reply.key, keys)
        } else if (reply.do === "press") {
            action(reply.key, keys)
        } else if (reply.do === "all") {
            submit("toggle", reply.key, true)
        } else if (!field && view.filter && !keys.meta && (!keys.ctrl || keys.alt)
                   && ((event.text && event.text.charCodeAt(0) >= 32) || key === Qt.Key_Backspace)) {
            navigate("find")
            if (key === Qt.Key_Backspace) {
                if (search.text.length)
                    search.remove(search.text.length - 1, search.text.length)
            } else {
                search.insert(search.text.length, event.text)
            }
        } else {
            event.accepted = false
        }
    }
    function released(event) {
        modifiers = heldDuring(event, false)
    }

    QQC2.Pane {
        id: body
        width: parent.width
        height: Math.min(implicitHeight, parent.height)
        padding: root.pad
        focus: true
        Keys.onPressed: function(event) {
            if (activeFocus)
                root.pressed(event)
        }
        Keys.onReleased: event => root.released(event)
        TapHandler {
            gesturePolicy: TapHandler.DragThreshold
            onPressedChanged: if (pressed) root.wake()
        }
        // The search field moves the grid under the pointer. A position
        // inside that grid can change without any motion in the window.
        HoverHandler {
            property point previous: Qt.point(-1, -1)
            onPointChanged: {
                if (!hovered)
                    return
                const scene = point.scenePosition
                const changed = previous.x >= 0 && (scene.x !== previous.x || scene.y !== previous.y)
                previous = scene
                const moved = root.place({op:"motion", x:scene.x, y:scene.y})
                if (!changed || (!moved && !root.moved) || root.quiet || root.redrawing)
                    return
                root.moved = true
                const pos = grid.mapFromItem(null, scene.x, scene.y)
                if (!grid.contains(pos))
                    return
                const index = grid.indexAt(pos.x + grid.contentX, pos.y + grid.contentY)
                if (index >= 0)
                    root.navigate("hover", root.view.entries[index].key)
            }
        }
        contentItem: ColumnLayout {
            spacing: Kirigami.Units.smallSpacing
            Kirigami.SearchField {
                id: search
                Layout.fillWidth: true
                visible: root.hasSearch
                objectName: root.view.filter?.key ?? ""
                Accessible.name: placeholderText
                placeholderText: root.view.filter?.label ?? ""
                autoAccept: false
                readonly property string requestedText: root.view.filter?.text ?? ""
                property string replayTicket: ""
                property string replay: ""
                function restore(value) {
                    replay = value
                    replayTicket = root.view.ticket
                }
                text: root.view.ticket === replayTicket ? replay : requestedText
                onActiveFocusChanged: if (activeFocus) root.focused(objectName)
                onTextChanged: root.fieldChanged(search)
                Keys.onPressed: event => root.pressed(event)
                Keys.onReleased: event => root.released(event)
            }
            GridView {
                id: grid
                objectName: "destinations"
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(root.rows * cellHeight, root.unit * 22)
                Layout.maximumHeight: Layout.preferredHeight
                Layout.maximumWidth: root.listingWidth
                Layout.alignment: Qt.AlignHCenter
                Layout.minimumHeight: cellHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cellWidth: Math.floor((width - (bar.visible ? bar.width : 0)) / root.columns)
                cellHeight: root.entryHeight
                keyNavigationEnabled: false
                model: root.view.entries.length
                delegate: Destination {
                    required property int index
                    width: grid.cellWidth
                    height: grid.cellHeight
                    entry: root.view.entries[index]
                    picker: root
                }
                QQC2.ScrollBar.vertical: QQC2.ScrollBar { id: bar }
            }
            RowLayout {
                Layout.fillWidth: true
                visible: root.view.ownLine && !root.view.filter?.found
                Kirigami.Icon {
                    visible: !!root.view.sign
                    source: root.view.sign?.icon ?? ""
                    Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                    Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                }
                QQC2.Label {
                    visible: !!root.view.sign
                    text: root.view.sign?.text ?? ""
                    textFormat: Text.PlainText
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    visible: !root.view.edit
                    textFormat: Text.PlainText
                    horizontalAlignment: Text.AlignHCenter
                    text: root.view.short ?? ""
                    elide: Text.ElideRight
                    QQC2.ToolTip.visible: address.hovered && root.moved
                    QQC2.ToolTip.text: root.view.link ?? ""
                    HoverHandler { id: address }
                }
                QQC2.TextField {
                    id: edit
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    objectName: root.view.edit?.key ?? ""
                    visible: !!root.view.edit
                    Accessible.name: root.view.edit?.label ?? ""
                    readonly property string requestedText: root.view.edit?.text ?? ""
                    property string replayTicket: ""
                    property string replay: ""
                    function restore(value) {
                        replay = value
                        replayTicket = root.view.ticket
                    }
                    text: root.view.ticket === replayTicket ? replay : requestedText
                    onActiveFocusChanged: if (activeFocus) root.focused(objectName)
                    onTextChanged: root.fieldChanged(edit)
                    Keys.onPressed: event => root.pressed(event)
                    Keys.onReleased: event => root.released(event)
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing
                Repeater {
                    model: root.view.before
                    delegate: Tool {}
                }
                QQC2.Label {
                    id: message
                    objectName: "pickerMessage"
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    horizontalAlignment: Text.AlignHCenter
                    textFormat: Text.PlainText
                    wrapMode: root.view.blocked ? Text.WordWrap : Text.NoWrap
                    elide: Text.ElideRight
                    text: root.hint
                    color: root.view.blocked || root.view.tone === "dialog-error" ? Kirigami.Theme.negativeTextColor
                        : root.view.tone === "dialog-warning" ? Kirigami.Theme.neutralTextColor : Kirigami.Theme.textColor
                    QQC2.ToolTip.visible: root.moved && statusHover.hovered && (truncated || !!root.view.link)
                    QQC2.ToolTip.text: text === root.view.short ? root.view.link : text
                    HoverHandler { id: statusHover }
                }
                Repeater {
                    model: root.view.after
                    delegate: Tool {}
                }
            }
            LinkChecks {
                visible: !!root.view.always || !!root.view.waiting
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                picker: root
            }
        }
    }

    component Tool: QQC2.ToolButton {
        required property var modelData
        objectName: modelData.key
        text: modelData.label
        Accessible.name: text
        icon.name: modelData.icon
        display: icon.name ? QQC2.AbstractButton.IconOnly : QQC2.AbstractButton.TextOnly
        enabled: modelData.enabled
        focusPolicy: Qt.NoFocus
        QQC2.ToolTip.visible: hovered && root.moved
        QQC2.ToolTip.text: text + (modelData.sequence ? " (" + modelData.sequence + ")" : "")
        onClicked: root.action(objectName)
    }

    ContextMenu {
        id: menu
        owner: root
        entries: []
        activate: (stamp, key) => {
            if (stamp === root.view.ticket && !root.answered && !root.pendingText()) {
                root.pending = null
                root.submit("press", key, root.held())
                root.answered = true
            }
        }
    }
    QQC2.Popup {
        id: popover
        modal: true
        focus: true
        // KWin may refuse a second popup without a recent input serial.
        // Leave enough room inside this window even for a keyboard action.
        property point target
        x: Math.max(root.pad, Math.min(root.width - width - root.pad, Math.round(target.x - width / 2)))
        y: Math.min(root.height - height - root.pad, target.y + root.pad)
        closePolicy: QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutside
        onClosed: root.go()
        contentItem: ColumnLayout {
            Image {
                id: codeImage
                objectName: "linkCode"
                readonly property var code: root.view.code
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: code ? code.side * code.square : 0
                Layout.preferredHeight: Layout.preferredWidth
                source: code ? "image://viareto-code/" + code.side + "/" + code.dots : ""
                cache: false
                smooth: false
                Accessible.role: Accessible.Graphic
                Accessible.name: code?.text ?? ""
            }
            QQC2.Label {
                Layout.fillWidth: true
                Layout.maximumWidth: codeImage.Layout.preferredWidth
                horizontalAlignment: Text.AlignHCenter
                text: root.view.code?.text ?? ""
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
            }
        }
    }
}
