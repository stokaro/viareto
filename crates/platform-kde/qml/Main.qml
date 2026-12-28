import QtQuick
import com.stokaro.viareto

Controller {
    id: controller

    property var windows: ({})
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
            const kind = view.kind === "picker" ? picker : view.kind === "table" ? records : preferences
            window = kind.createObject(null, {view: view, controller: controller})
            if (!window) {
                Qt.exit(1)
                return
            }
            windows[view.surface] = window
            window.show()
            if (view.kind !== "picker" || !view.quiet)
                window.requestActivate()
        }
    }
    onDismiss: function(surface) {
        const window = windows[surface]
        if (window) {
            delete windows[surface]
            window.hide()
            window.destroy()
        }
    }
}
