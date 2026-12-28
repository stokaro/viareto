import QtQuick
import QtQuick.Controls as QQC2

QQC2.Menu {
    id: root
    required property var owner
    required property var entries
    // A table may renew this ticket after checking the entire row. A
    // delegate from an earlier opening must never use the new ticket.
    property int opening: 0
    property string ticket
    property bool keysEnabled: false
    property bool alternate: false
    property real extraWidth: 0
    property var activate: (stamp, key) => owner.controller.respond(JSON.stringify({
        ticket: stamp, action: "press", key: key, value: owner.held()
    }))

    function fill(menu, list, original) {
        for (const entry of list) {
            if (entry.kind === "separator") {
                menu.addItem(separator.createObject(menu.contentItem))
            } else if (entry.kind === "submenu") {
                const child = submenu.createObject(menu, {
                    title: entry.label, enabled: menu.enabled && entry.enabled
                })
                if (entry.icon?.startsWith("file:"))
                    child.icon.source = entry.icon
                else
                    child.icon.name = entry.icon ?? ""
                child.cascade = menu.cascade
                fill(child, entry.items, original)
                menu.addMenu(child)
                if (keysEnabled) {
                    // A pointer left over the parent can have a pending
                    // hover even after Escape closes the submenu. Reset
                    // the selection and put the keyboard back on that item.
                    child.closed.connect(() => {
                        const at = menu.currentIndex
                        if (menu.visible && at >= 0 && menu.menuAt(at) === child) {
                            menu.currentIndex = -1
                            menu.currentIndex = at
                        }
                    })
                }
                extraWidth = Math.max(extraWidth, child.implicitWidth)
                menu.itemAt(menu.count - 1).objectName = "submenu/" + entry.label
            } else {
                menu.addItem(action.createObject(menu.contentItem, {
                    description: entry, original: original, available: menu.enabled
                }))
            }
        }
    }
    Component {
        id: action
        QQC2.MenuItem {
            required property var description
            required property int original
            required property bool available
            objectName: description.key ?? ""
            id: item
            Keys.onPressed: function(event) {
                if (root.keysEnabled && event.key === Qt.Key_Alt)
                    root.alternate = true
            }
            Keys.onReleased: function(event) {
                if (event.key === Qt.Key_Alt)
                    root.alternate = false
            }
            action: QQC2.Action {
                enabled: item.available && !!item.description.enabled
                text: root.alternate && item.description.alternate
                    ? item.description.alternate : item.description.label
                icon.name: item.description.badge || item.description.icon?.startsWith("file:")
                    ? "" : item.description.icon ?? ""
                icon.source: item.description.badge ? root.owner.controller.profileIcon(
                      JSON.stringify({icon: item.description.icon, badge: item.description.badge}))
                    : item.description.icon?.startsWith("file:") ? item.description.icon : ""
                icon.color: "transparent"
                checkable: item.description.checked !== null && item.description.checked !== undefined
                checked: !!item.description.checked
                shortcut: root.keysEnabled && root.visible && item.original === root.opening
                    ? item.description.sequence ?? "" : ""
                onTriggered: {
                    if (item.original === root.opening) {
                        root.activate(root.ticket, item.description.key)
                        root.dismiss()
                    }
                }
            }
        }
    }
    Component { id: submenu; QQC2.Menu {} }
    Component { id: separator; QQC2.MenuSeparator {} }
    onAboutToShow: {
        alternate = false
        rebuild()
    }
    function rebuild() {
        while (count > 0) {
            if (menuAt(0))
                removeMenu(menuAt(0))
            else
                removeItem(itemAt(0))
        }
        extraWidth = 0
        ticket = owner.view.ticket
        fill(root, entries, ++opening)
    }
}
