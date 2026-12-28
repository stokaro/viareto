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
    property var activate: (stamp, key) => owner.controller.respond(JSON.stringify({
        ticket: stamp, action: "press", key: key, value: owner.held()
    }))

    function fill(menu, list, original) {
        for (const entry of list) {
            if (entry.kind === "separator") {
                menu.addItem(separator.createObject(menu.contentItem))
            } else if (entry.kind === "submenu") {
                const child = submenu.createObject(menu, {title: entry.label, enabled: entry.enabled})
                fill(child, entry.items, original)
                menu.addMenu(child)
            } else {
                menu.addItem(action.createObject(menu.contentItem, {description: entry, original: original}))
            }
        }
    }
    Component {
        id: action
        QQC2.MenuItem {
            required property var description
            required property int original
            objectName: description.key ?? ""
            enabled: !!description.enabled
            text: description.label
            icon.name: description.icon ?? ""
            checkable: description.checked !== null && description.checked !== undefined
            checked: !!description.checked
            onTriggered: {
                if (original === root.opening)
                    root.activate(root.ticket, description.key)
            }
        }
    }
    Component { id: submenu; QQC2.Menu {} }
    Component { id: separator; QQC2.MenuSeparator {} }
    onAboutToShow: {
        while (count > 0) {
            if (menuAt(0))
                removeMenu(menuAt(0))
            else
                removeItem(itemAt(0))
        }
        ticket = owner.view.ticket
        fill(root, entries, ++opening)
    }
}
