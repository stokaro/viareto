import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: items
    property var line: null
    readonly property var description: line?.field ?? ({})
    readonly property var rows: description.lines ?? []
    readonly property var selected: description.selected ?? []
    readonly property var order: description.reorder
    readonly property int current: rows.findIndex(row => row.key === selected[0])
    property int draggingOver: -1
    spacing: Kirigami.Units.smallSpacing

    function submit(action, value) {
        line.window.submit(action, line.key, value)
    }
    function select(index, modifiers) {
        if (index < 0 || index >= rows.length)
            return
        const key = rows[index].key
        if (modifiers.shift && current >= 0) {
            const range = rows.slice(Math.min(index, current), Math.max(index, current) + 1)
            submit("select", range.map(row => row.key))
        } else if (modifiers.ctrl) {
            submit("select", selected.includes(key) ? selected.filter(value => value !== key) : selected.concat(key))
        } else if (selected.length !== 1 || selected[0] !== key) {
            submit("select", [key])
        }
    }
    // Keys for the row must leave an editor inside it alone.
    readonly property bool onRow: line?.window.activeFocusItem === list
        || line?.window.activeFocusItem === list.currentItem
    function step(event, offset) {
        const index = list.currentIndex
        if (order && event.modifiers === Qt.AltModifier) {
            if (onRow)
                move(index, index + offset)
            else
                event.accepted = false
        } else {
            select(index + offset, line.window.held())
        }
    }
    function toggle(event, index) {
        const control = rows[index]?.rows?.find(row => row.enabled)
        if (!onRow || event.modifiers !== Qt.NoModifier || control?.field.kind !== "toggle") {
            event.accepted = false
            return
        }
        line.window.submit("toggle", control.key, !control.field.on)
    }
    function move(index, target) {
        if (!order || index === target || index < 0 || target < 0 || target >= rows.length)
            return
        const next = index < target ? target + 1 : target
        submit("move", {item: rows[index].key, before: rows[next]?.key ?? null})
    }

    QQC2.Label {
        Layout.fillWidth: true
        visible: items.rows.length === 0
        text: items.description.empty ?? ""
        color: Kirigami.Theme.disabledTextColor
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    QQC2.Frame {
        Layout.fillWidth: true
        visible: items.rows.length > 0
        padding: Kirigami.Units.smallSpacing
        contentItem: ListView {
            id: list
            objectName: items.line?.key ?? ""
            clip: true
            activeFocusOnTab: true
            Accessible.name: items.line?.label ?? ""
            model: items.rows.length
            // The delegate widths and the scroll bar settle together.
            // Report the resulting height to the surrounding layout once.
            Binding on implicitHeight {
                value: Math.min(list.contentHeight, Kirigami.Units.gridUnit * 19)
                delayed: true
            }
            boundsBehavior: Flickable.StopAtBounds
            currentIndex: items.current
            keyNavigationEnabled: false
            QQC2.ScrollBar.vertical: QQC2.ScrollBar { id: scrollbar }
            Keys.onReturnPressed: if (currentIndex >= 0) items.submit("open", items.rows[currentIndex].key)
            Keys.onDeletePressed: if (items.description.remove && items.selected.length) items.submit("remove", items.selected)
            Keys.onDownPressed: event => items.step(event, 1)
            Keys.onUpPressed: event => items.step(event, -1)
            Keys.onSpacePressed: event => items.toggle(event, currentIndex)

            delegate: QQC2.ItemDelegate {
                id: delegate
                required property int index
                readonly property var record: items.rows[index] ?? ({})
                width: list.width - (scrollbar.visible ? scrollbar.width : 0)
                objectName: record.key ?? ""
                highlighted: items.draggingOver >= 0 ? items.draggingOver === index : items.selected.includes(record.key)
                Accessible.name: record.label ?? ""
                Accessible.description: record.detail ?? ""
                onClicked: {
                    delegate.forceActiveFocus(Qt.MouseFocusReason)
                    items.select(index, items.line.window.held())
                }
                onDoubleClicked: items.submit("open", record.key)
                Keys.onSpacePressed: event => items.toggle(event, index)
                contentItem: ColumnLayout {
                    RowLayout {
                        Layout.fillWidth: true
                        visible: !!delegate.record.label || !!delegate.record.detail || !!items.order || !!delegate.record.menu?.length
                        Kirigami.Icon {
                            visible: !!items.order
                            objectName: delegate.objectName + "/handle"
                            source: "handle-sort"
                            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                            DragHandler {
                                target: null
                                enabled: !!items.order
                                cursorShape: active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                onCentroidChanged: {
                                    if (!active)
                                        return
                                    const point = parent.mapToItem(list.contentItem, centroid.position)
                                    items.draggingOver = list.indexAt(1, point.y)
                                }
                                onActiveChanged: {
                                    if (!active) {
                                        const target = items.draggingOver
                                        items.draggingOver = -1
                                        items.move(delegate.index, target)
                                    }
                                }
                            }
                        }
                        Kirigami.Icon {
                            visible: !!delegate.record.icon
                            source: delegate.record.icon ?? ""
                            Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                        }
                        Kirigami.Icon {
                            visible: !!delegate.record.badge?.icon
                            source: delegate.record.badge?.icon ?? ""
                            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                        }
                        QQC2.Label {
                            visible: text.length > 0
                            text: delegate.record.badge?.label ?? ""
                            textFormat: Text.PlainText
                            color: delegate.record.badge?.color ?? Kirigami.Theme.textColor
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            QQC2.Label {
                                Layout.fillWidth: true
                                visible: text.length > 0
                                text: delegate.record.label ?? ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                visible: text.length > 0
                                text: delegate.record.detail ?? ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                            }
                        }
                        QQC2.ToolButton {
                            visible: !!delegate.record.menu?.length
                            objectName: delegate.objectName + "/menu"
                            Accessible.name: delegate.record.label ?? ""
                            icon.name: "application-menu"
                            onClicked: menu.popup()
                        }
                    }
                    Repeater {
                        model: delegate.record.rows?.length ?? 0
                        delegate: Field {
                            required property int index
                            window: items.line.window
                            row: delegate.record.rows?.[index] ?? null
                            Layout.fillWidth: true
                        }
                    }
                    QQC2.Label {
                        Layout.fillWidth: true
                        visible: text.length > 0
                        text: delegate.record.problem ?? ""
                        color: Kirigami.Theme.negativeTextColor
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                }
                ContextMenu {
                    id: menu
                    owner: items.line.window
                    entries: delegate.record.menu ?? []
                }
                TapHandler {
                    enabled: menu.entries.length > 0
                    acceptedButtons: Qt.RightButton
                    onTapped: menu.popup()
                }
                Keys.onMenuPressed: if (menu.entries.length) menu.popup()
            }
        }
    }
    RowLayout {
        Layout.fillWidth: true
        visible: !!items.order || !!items.description.remove
        QQC2.Button {
            visible: !!items.order
            objectName: list.objectName + "/up"
            text: items.order?.up ?? ""
            icon.name: "arrow-up"
            enabled: items.selected.length === 1 && items.current > 0
            onClicked: items.move(items.current, items.current - 1)
        }
        QQC2.Button {
            visible: !!items.order
            objectName: list.objectName + "/down"
            text: items.order?.down ?? ""
            icon.name: "arrow-down"
            enabled: items.selected.length === 1 && items.current >= 0 && items.current + 1 < items.rows.length
            onClicked: items.move(items.current, items.current + 1)
        }
        QQC2.Button {
            visible: !!items.description.remove
            objectName: list.objectName + "/remove"
            text: items.description.remove ?? ""
            icon.name: "list-remove"
            enabled: items.selected.length > 0
            onClicked: items.submit("remove", items.selected)
        }
    }
}
