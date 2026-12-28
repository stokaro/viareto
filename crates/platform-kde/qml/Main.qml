import QtQuick
import com.stokaro.viareto

Controller {
    id: controller

    property var windows: ({})
    property var tray: null
    property bool hasTray: true
    readonly property bool needsMenu: !!tray && (!hasTray || !tray.view.visible)
    property Component commands: Component { TrayWindow {} }
    onTrayAvailable: present => hasTray = present
    onShowMenu: openCommands()
    function openCommands() {
        if (tray)
            tray.toggle()
    }
    property Component preferences: Component { Preferences {} }
    property Component records: Component { RecordsWindow {} }
    property Component picker: Component { BrowserPicker {} }

    Component.onCompleted: ready()
    onDraw: function(text) {
        const view = JSON.parse(text)
        let window = windows[view.surface]
        if (window) {
            window.replace(view)
        } else {
            const kind = view.kind === "picker" ? picker : view.kind === "table" ? records
                : view.kind === "tray" ? commands : preferences
            window = kind.createObject(null, {view: view, controller: controller})
            if (!window) {
                Qt.exit(1)
                return
            }
            windows[view.surface] = window
            if (view.kind === "tray") {
                tray = window
                return
            }
            window.show()
            if (view.kind !== "picker" || !view.quiet)
                window.requestActivate()
        }
    }
    onDismiss: function(surface) {
        const window = windows[surface]
        if (window) {
            if (tray === window)
                tray = null
            delete windows[surface]
            window.hide()
            window.destroy()
        }
    }
}
