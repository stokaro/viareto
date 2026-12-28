import QtQuick
import org.kde.layershell 1.0 as Layers

// Wayland sends the position only to the surface under the pointer.
// The cover takes no keyboard and has no click actions.
Window {
    id: cover
    required property var owner
    required property var output
    screen: output
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowDoesNotAcceptFocus
    color: Qt.rgba(0, 0, 0, 0.005)
    width: screen.width
    height: screen.height
    Layers.Window.scope: "viareto-pointer"
    Layers.Window.layer: Layers.Window.LayerOverlay
    Layers.Window.exclusionZone: -1
    Layers.Window.anchors: Layers.Window.AnchorTop | Layers.Window.AnchorLeft
        | Layers.Window.AnchorBottom | Layers.Window.AnchorRight
    Layers.Window.keyboardInteractivity: Layers.Window.KeyboardInteractivityNone

    property bool waiting: true
    onFrameSwapped: {
        if (waiting) {
            waiting = false
            owner.drawn()
        }
    }
    HoverHandler {
        onPointChanged: {
            if (hovered)
                owner.found(cover.output, point.scenePosition)
        }
    }
}
