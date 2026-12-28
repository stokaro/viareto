import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import com.stokaro.viareto

// A desktop panel cannot open its menu on request. Host the same
// commands in a tool window for shortcuts and for a missing tray.
QQC2.ApplicationWindow {
    id: root
    required property var controller
    required property var view
    property bool hadFocus: false
    property var spot: null
    // Keep the space for a submenu on the side with more room.
    readonly property bool onRight: spot ? spot.pointer.x - spot.origin.x > spot.size.x / 2 : view.rtl
    property bool closing: false
    property var again: null
    readonly property var message: question.item
    readonly property int pad: Kirigami.Units.smallSpacing
    readonly property bool asking: !!view.dialog
    property alias alternate: commands.alternate
    readonly property bool showsCommands: commands.visible && !asking && !closing
    function closeCommands() {
        commands.dismiss()
    }

    title: view.dialog?.title ?? view.title
    objectName: view.surface
    color: "transparent"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    // A shortcut on Wayland has no pointer grab for a popup window.
    // Leave space for the desktop menu to cascade inside this window.
    width: Math.min(spot?.size.x ?? Screen.desktopAvailableWidth, commands.implicitWidth +
                    Math.max(commands.implicitWidth, commands.extraWidth) + 2 * pad)
    height: Math.min(spot?.size.y ?? Screen.desktopAvailableHeight, commands.implicitHeight + 2 * pad)
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true
    onClosing: function(event) {
        event.accepted = false
        if (asking)
            submit("close")
        else
            commands.dismiss()
    }
    onActiveChanged: {
        if (active)
            hadFocus = true
        else if (hadFocus && !asking && commands.visible)
            commands.dismiss()
    }
    function held() {
        const flags = controller.modifiers()
        return { ctrl: !!(flags & Qt.ControlModifier), alt: !!(flags & Qt.AltModifier),
            shift: !!(flags & Qt.ShiftModifier), meta: !!(flags & Qt.MetaModifier) }
    }
    function submit(action, key, value) {
        controller.respond(JSON.stringify({ticket: view.ticket, action: action, key: key,
            value: action === "press" && value === undefined ? held() : value}))
    }
    function replace(next) {
        const wasAsking = asking
        view = next
        if (asking) {
            again = null
            commands.dismiss()
            hide()
        } else if (wasAsking) {
            hide()
        } else if (commands.visible) {
            commands.rebuild()
        }
    }
    MenuShape { id: shape }
    function collectPanels(menu, panels) {
        panels.push(menu.background ?? menu.contentItem)
        for (let i = 0; i < menu.count; ++i) {
            const child = menu.menuAt(i)
            if (child?.visible)
                collectPanels(child, panels)
        }
    }
    function shapeMenu() {
        if (spot && commands.visible) {
            const panels = []
            collectPanels(commands, panels)
            shape.apply(root, panels)
        }
    }
    // A submenu moves as it opens. Follow the actual Qt Quick items
    // on the GUI thread before each frame reaches the renderer.
    onAfterAnimating: shapeMenu()
    function positionMenu() {
        if (!spot || !commands.visible)
            return
        const near = spot.pointer
        const start = spot.origin
        const size = spot.size
        const left = near.x - (onRight ? width - pad : pad)
        x = Math.max(start.x, Math.min(left, start.x + size.x - width))
        y = Math.max(start.y, Math.min(near.y - pad, start.y + size.y - height))
    }
    onWidthChanged: if (visible && spot) Qt.callLater(positionMenu)
    onHeightChanged: if (visible && spot) Qt.callLater(positionMenu)
    function toggle(token) {
        if (asking)
            return
        if (closing) {
            again = token
            return
        }
        if (commands.visible) {
            commands.dismiss()
            return
        }
        hadFocus = active
        const description = controller.xPosition()
        spot = description ? JSON.parse(description) : null
        if (spot && Qt.application.screens[spot.index])
            screen = Qt.application.screens[spot.index]
        commands.open()
        positionMenu()
        shapeMenu()
        show()
        controller.present(root, token)
        controller.opening()
    }
    ContextMenu {
        id: commands
        owner: root
        entries: root.view.entries
        keysEnabled: true
        cascade: true
        x: root.onRight ? root.width - width - root.pad : root.pad
        y: root.pad
        width: Math.min(implicitWidth, root.width - 2 * root.pad)
        height: Math.min(implicitHeight, root.height - 2 * root.pad)
        onAboutToHide: root.closing = true
        onClosed: {
            root.closing = false
            if (!root.asking) {
                // An immediate reopen must keep the host mapped. The
                // compositor may deliver the old focus loss after the
                // new menu has taken the keyboard.
                if (root.again !== null)
                    Qt.callLater(root.toggle, root.again)
                else
                    root.hide()
            }
            root.again = null
        }
    }
    Loader {
        id: question
        active: root.asking
        sourceComponent: Component { TrayMessage { owner: root } }
    }
}
