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
    property var pickerKind: null
    function question() {
        if (pickerKind)
            return pickerKind
        pickerKind = picker
        // Load the optional module only on a compositor offering layers.
        // On X11 and Mutter, use the normal tool window.
        if (Qt.platform.pluginName.startsWith("wayland") && controller.layers()) {
            const layer = Qt.createComponent(Qt.resolvedUrl("LayerPicker.qml"), Component.PreferSynchronous)
            if (layer.status === Component.Ready)
                pickerKind = layer
            else
                console.warn(layer.errorString())
        }
        return pickerKind
    }

    Component.onCompleted: ready()
    onDraw: function(text) {
        const view = JSON.parse(text)
        let window = windows[view.surface]
        if (window) {
            window.replace(view)
        } else {
            const kind = view.kind === "picker" ? question() : view.kind === "table" ? records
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
            if (view.kind === "picker") {
                window.present()
            } else {
                window.show()
                window.requestActivate()
            }
        }
    }
    onDismiss: function(surface) {
        const window = windows[surface]
        if (window) {
            if (tray === window)
                tray = null
            delete windows[surface]
            if (window.view.kind === "picker")
                window.stopLooking()
            window.hide()
            window.destroy()
        }
    }
}
