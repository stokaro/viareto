import QtQuick
import QtQuick.Controls as QQC2

QQC2.Menu {
    id: root
    required property var owner
    required property var entries
    readonly property string ticket: owner.view.ticket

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
            required property string original
            objectName: description.key ?? ""
            enabled: !!description.enabled
            text: description.label
            icon.name: description.icon ?? ""
            checkable: description.checked !== null && description.checked !== undefined
            checked: !!description.checked
            onTriggered: root.owner.controller.respond(JSON.stringify({
                ticket: original, action: "press", key: description.key, value: root.owner.held()
            }))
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
        fill(root, entries, ticket)
    }
}
