import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import com.stokaro.viareto

FrameWindow {
    id: root
    width: Kirigami.Units.gridUnit * 50
    height: Kirigami.Units.gridUnit * 33
    pageStack.globalToolBar.style: Kirigami.ApplicationHeaderStyle.None
    readonly property var lines: view.lines
    readonly property var selected: view.selected
    readonly property bool empty: !lines.length
    property bool following: view.follows
    property string cursor: ""
    property string anchor: ""
    readonly property var widths: view.columns.map(column => {
        if (column.example === null)
            return 0
        return Math.ceil(Math.max(metrics.advanceWidth(column.example), metrics.advanceWidth(column.label)))
            + Kirigami.Units.gridUnit * 3 + Kirigami.Units.smallSpacing
    })
    FontMetrics { id: metrics; font: root.font }
    Records { id: records }
    function columnWidth(index) {
        const fixed = grid.explicitColumnWidth(index)
        if (fixed > 0)
            return fixed
        if (widths[index] > 0)
            return widths[index]
        let space = grid.width - scrollbar.width
        let count = 0
        for (let i = 0; i < widths.length; ++i) {
            const size = grid.explicitColumnWidth(i) > 0 ? grid.explicitColumnWidth(i) : widths[i]
            if (size === 0)
                count++
            else
                space -= size
        }
        return Math.max(Kirigami.Units.gridUnit * 6, Math.floor(space / Math.max(1, count)))
    }
    function indexOf(key) {
        return key ? lines.findIndex(line => line.key === key) : -1
    }
    function rowAt(start, direction) {
        for (let i = start; i >= 0 && i < lines.length; i += direction) {
            if (lines[i].key)
                return i
        }
        return -1
    }
    function select(at, modifiers) {
        const key = lines[at]?.key
        if (!key)
            return
        cursor = key
        const base = indexOf(anchor)
        if (modifiers & Qt.ShiftModifier && base >= 0) {
            const range = lines.slice(Math.min(at, base), Math.max(at, base) + 1)
            submit("select", view.key, range.filter(line => line.key).map(line => line.key))
        } else {
            anchor = key
            if (modifiers & Qt.ControlModifier)
                submit("select", view.key, selected.includes(key) ? selected.filter(value => value !== key) : selected.concat(key))
            else if (selected.length !== 1 || selected[0] !== key)
                submit("select", view.key, [key])
        }
    }
    function move(start, direction, modifiers) {
        const at = rowAt(start, direction)
        if (at >= 0) {
            select(at, modifiers)
            grid.positionViewAtRow(at, TableView.Contain)
        }
    }

    // Keep an anchor by key. Dropping the oldest group at the log limit
    // can change the number of every row above the one in view.
    function replace(next) {
        const follow = next.follows && (empty || following || grid.atYEnd)
        following = follow
        const top = grid.topRow
        const first = rowAt(Math.max(0, top), 1)
        const before = lines[first]?.key
        const offset = first - top
        const field = activeFocusItem
        const editing = field?.editingKey === "search"
        const text = editing ? field.text : ""
        const changed = editing && text !== field.requestedText
        const caret = editing ? field.cursorPosition : 0
        const start = editing ? field.selectionStart : 0
        const end = editing ? field.selectionEnd : 0
        if (menu.visible) {
            // A secondary click selects and opens the menu in one step.
            // Selection often comes back before the user chooses a command.
            const current = next.lines.find(line => line.key === menu.targetRow.key)
            if (!next.dialog && next.selected.length === 1 && next.selected[0] === current?.key
                    && JSON.stringify(current) === JSON.stringify(menu.targetRow))
                menu.ticket = next.ticket
            else
                menu.dismiss()
        }
        redrawing = true
        view = next
        records.replace(view.columns, lines)
        if (indexOf(cursor) < 0)
            cursor = selected[0] ?? ""
        if (indexOf(anchor) < 0)
            anchor = cursor
        const replay = changed && field.requestedText !== text
        if (editing && (replay || field.requestedText === text)) {
            if (replay)
                field.restore(text)
            if (start !== end)
                field.select(caret === start ? end : start, caret)
            else
                field.cursorPosition = caret
        }
        redrawing = false
        if (replay)
            submit("type", field.objectName, text)
        const at = indexOf(before)
        Qt.callLater(function() {
            if (view.ticket !== next.ticket || empty)
                return
            grid.forceLayout()
            if (follow)
                scrollToEnd()
            else if (at >= 0 && at !== first)
                grid.positionViewAtRow(Math.max(0, at - offset), TableView.AlignTop)
        })
    }

    Component.onCompleted: {
        records.replace(view.columns, lines)
        cursor = selected[0] ?? ""
        anchor = cursor
    }
    function scrollToEnd() {
        if (following && grid.rows === lines.length && !empty && grid.height > 0) {
            grid.positionViewAtRow(grid.rows - 1, TableView.AlignBottom)
            following = false
        }
    }
    pageStack.initialPage: Kirigami.Page {
        id: page
        ColumnLayout {
            anchors.fill: parent
            RowLayout {
                id: tools
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Repeater {
                    model: root.view.tools.length
                    delegate: Loader {
                        id: tool
                        required property int index
                        readonly property var row: root.view.tools[index]
                        readonly property bool search: row.field.kind === "search"
                        Layout.fillWidth: search
                        Layout.maximumWidth: search ? Kirigami.Units.gridUnit * 26 : implicitWidth
                        sourceComponent: search ? searchBox : filter
                        Component {
                            id: searchBox
                            Kirigami.SearchField {
                                objectName: tool.row.key
                                enabled: tool.row.enabled
                                Accessible.name: tool.row.label
                                autoAccept: false
                                placeholderText: tool.row.field.example ?? tool.row.label
                                readonly property string editingKey: "search"
                                readonly property string requestedText: tool.row.field.value
                                property string replayTicket: ""
                                property string replayText: ""
                                function restore(value) {
                                    replayText = value
                                    replayTicket = root.view.ticket
                                }
                                text: root.view.ticket === replayTicket ? replayText : requestedText
                                onTextChanged: {
                                    if (activeFocus && text !== requestedText)
                                        root.submit("type", objectName, text)
                                }
                            }
                        }
                        Component {
                            id: filter
                            RowLayout {
                                QQC2.Label {
                                    visible: text.length > 0
                                    text: tool.row.label
                                    textFormat: Text.PlainText
                                }
                                QQC2.ComboBox {
                                    id: options
                                    objectName: tool.row.key
                                    enabled: tool.row.enabled
                                    Accessible.name: tool.row.label
                                    model: tool.row.field.options
                                    textRole: "label"
                                    currentIndex: tool.row.field.index ?? -1
                                    implicitContentWidthPolicy: QQC2.ComboBox.WidestText
                                    onActivated: function(index) {
                                        if (model[index]?.enabled)
                                            root.submit("choose", objectName, model[index].key)
                                    }
                                }
                            }
                        }
                    }
                }
                Item { Layout.fillWidth: true }
            }
            Repeater {
                model: root.view.notes.length
                delegate: Field {
                    required property int index
                    row: root.view.notes[index]
                    window: root
                    Layout.fillWidth: true
                }
            }
            QQC2.HorizontalHeaderView {
                id: header
                objectName: root.view.key + "/header"
                Layout.fillWidth: true
                syncView: grid
                clip: true
                resizableColumns: true
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                TableView {
                    id: grid
                    onLayoutChanged: if (root.following && bottomRow >= 0) Qt.callLater(root.scrollToEnd)
                    objectName: root.view.key
                    Accessible.name: root.view.label
                    anchors.fill: parent
                    clip: true
                    activeFocusOnTab: true
                    model: records
                    columnWidthProvider: root.columnWidth
                    onWidthChanged: Qt.callLater(forceLayout)
                    boundsBehavior: Flickable.StopAtBounds
                    pointerNavigationEnabled: false
                    keyNavigationEnabled: false
                    QQC2.ScrollBar.vertical: QQC2.ScrollBar { id: scrollbar }
                    QQC2.ScrollBar.horizontal: QQC2.ScrollBar {}
                    readonly property int focusRow: root.indexOf(root.cursor)
                    Keys.onPressed: function(event) {
                        const at = focusRow
                        if (event.matches(StandardKey.Copy) && root.selected.length) {
                            root.submit("copy", root.view.key, root.selected)
                        } else if (event.matches(StandardKey.SelectAll)) {
                            root.submit("select", root.view.key, root.lines.filter(line => line.key).map(line => line.key))
                        } else if (event.key === Qt.Key_Delete && root.selected.length && root.view.removes) {
                            root.submit("remove", root.view.key, root.selected)
                        } else if (event.key === Qt.Key_Down || event.key === Qt.Key_Home) {
                            root.move(event.key === Qt.Key_Home ? 0 : at + 1, 1, event.modifiers)
                        } else if (event.key === Qt.Key_Up || event.key === Qt.Key_End) {
                            root.move(event.key === Qt.Key_End || at < 0 ? root.lines.length - 1 : at - 1, -1, event.modifiers)
                        } else if (event.key === Qt.Key_PageUp || event.key === Qt.Key_PageDown) {
                            const step = Math.max(1, bottomRow - topRow)
                            if (event.key === Qt.Key_PageUp)
                                root.move(Math.max(0, at - step), 1, event.modifiers)
                            else
                                root.move(Math.min(root.lines.length - 1, at + step), -1, event.modifiers)
                        } else if (at >= 0 && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
                            root.submit("open", root.view.key, root.cursor)
                        } else if (at >= 0 && event.key === Qt.Key_Menu) {
                            root.menuFor(at)
                        } else if (event.text && event.text.trim().length
                                   && !(event.modifiers & (Qt.ControlModifier | Qt.MetaModifier | Qt.AltModifier))) {
                            const search = root.view.tools.find(tool => tool.field.kind === "search")
                            const field = search && root.locate(tools, search.key)
                            if (!field)
                                return
                            field.forceActiveFocus(Qt.ShortcutFocusReason)
                            field.insert(field.length, event.text)
                        } else {
                            return
                        }
                        event.accepted = true
                    }

                    // Both the group labels and the cells use the system's
                    // delegate. Only rows with record keys accept input.
                    delegate: QQC2.ItemDelegate {
                        id: cell
                        required property int row
                        required property int column
                        required property var model
                        readonly property string title: model.display ?? ""
                        readonly property var record: root.lines[row] ?? ({})
                        readonly property var field: record.cells?.[column]
                        objectName: record.key ? record.key + "/" + column : ""
                        implicitHeight: Kirigami.Units.gridUnit * 2
                        focusPolicy: Qt.NoFocus
                        highlighted: !!record.key && root.selected.includes(record.key)
                        Accessible.name: column === 0 ? (record.label ?? title) : title
                        contentItem: RowLayout {
                            Kirigami.Icon {
                                visible: !!cell.field?.icon
                                source: cell.field?.icon ?? ""
                                Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                                Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                font.bold: !cell.record.key
                                text: cell.title
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                color: {
                                    if (cell.highlighted)
                                        return Kirigami.Theme.highlightedTextColor
                                    switch (cell.field?.tone) {
                                        case "secondary": return Kirigami.Theme.disabledTextColor
                                        case "dialog-warning": return Kirigami.Theme.neutralTextColor
                                        case "dialog-error": return Kirigami.Theme.negativeTextColor
                                        case "dialog-positive": return Kirigami.Theme.positiveTextColor
                                        default: return Kirigami.Theme.textColor
                                    }
                                }
                            }
                        }
                        onClicked: {
                            grid.forceActiveFocus(Qt.MouseFocusReason)
                            root.select(row, root.controller.modifiers())
                        }
                        onDoubleClicked: if (record.key) root.submit("open", root.view.key, record.key)
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            enabled: !!cell.record.menu?.length
                            onTapped: root.menuFor(cell.row)
                        }
                    }
                }
                Kirigami.PlaceholderMessage {
                    objectName: "emptyTable"
                    anchors.centerIn: parent
                    visible: root.empty
                    width: parent.width - Kirigami.Units.largeSpacing * 2
                    text: root.view.empty
                }
            }
        }
    }

    function menuFor(at) {
        const row = lines[at]
        if (row.menu?.length) {
            select(at, Qt.NoModifier)
            menu.targetRow = row
            menu.entries = row.menu
            menu.popup()
        }
    }
    ContextMenu {
        id: menu
        property var targetRow
        owner: root
        entries: []
    }
}
