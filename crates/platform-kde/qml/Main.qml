import QtQuick
import org.kde.kwindowsystem 1.0 as KDE
import com.stokaro.viareto

Controller {
    id: controller

    property var windows: ({})
    property var tray: null
    property bool hasTray: true
    readonly property bool needsMenu: !!tray && (!hasTray || !tray.view.visible)
    property Component commands: Component { TrayWindow {} }
    onTrayAvailable: present => hasTray = present
    onShowMenu: token => openCommands(token)
    function openCommands(token = "") {
        if (tray)
            tray.toggle(token)
    }
    function present(window, token) {
        if (!window)
            return
        if (window.visibility === Window.Minimized)
            window.showNormal()
        if (token && KDE.KWindowSystem.isPlatformWayland) {
            // KDE stores the last token. Do not leave it available to
            // any later activation, even if the compositor declines.
            KDE.KWindowSystem.setCurrentXdgActivationToken(token)
            try {
                KDE.KWindowSystem.activateWindow(window)
            } finally {
                KDE.KWindowSystem.setCurrentXdgActivationToken("")
            }
        } else {
            window.requestActivate()
        }
    }
    onAnnounce: function(surface, words) {
        const window = windows[surface]
        if (!window || !words)
            return
        const target = window.view.kind === "tray" && window.message ? window.message : window
        if (!target.visible)
            return
        // Qt Quick added announcements in 6.8.
        const accessible = target.contentItem.Accessible
        if (typeof accessible.announce === "function")
            accessible.announce(words, Accessible.AnnouncementPoliteness.Polite)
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
    onDraw: function(text, token) {
        const view = JSON.parse(text)
        let window = windows[view.surface]
        if (window) {
            const wasAsking = !!window.view.dialog
            window.replace(view)
            if (view.kind === "tray") {
                if (view.dialog && (!wasAsking || view.present))
                    present(window.message, token)
            } else if (view.present && (view.kind !== "picker" || (!window.quiet && window.visible))) {
                present(window, token)
            }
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
                if (view.dialog)
                    present(window.message, token)
                return
            }
            if (view.kind === "picker") {
                window.present(token)
            } else {
                window.restoreSize()
                window.show()
                present(window, token)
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
            else if (window.view.kind !== "tray") {
                window.recordingShortcut = null
                window.tellSize()
            }
            window.hide()
            window.destroy()
        }
    }
}
