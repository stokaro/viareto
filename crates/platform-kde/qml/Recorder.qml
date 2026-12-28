import QtQuick
import org.kde.kquickcontrols as KQuickControls

KQuickControls.KeySequenceItem {
    id: recorder
    required property var field
    property int scan: 0
    property int held: 0
    property int logicalKey: 0
    property bool pending: false
    property bool released: false
    objectName: field.key
    Accessible.name: field.label
    Accessible.description: field.row?.help ?? ""
    modifierOnlyAllowed: false
    modifierlessAllowed: true
    multiKeyShortcutsAllowed: false
    // The application checks global conflicts with the rest of the model.
    checkForConflictsAgainst: 0
    keySequence: field.field.sequence ?? ""

    function arm() {
        scan = 0
        held = 0
        logicalKey = 0
        pending = released = false
        field.window.recordingShortcut = recorder
    }
    function stop() {
        up.stop()
        if (field.window.recordingShortcut === recorder)
            field.window.recordingShortcut = null
        scan = 0
        held = 0
        pending = released = false
    }
    function stopIfCanceled() {
        if (!recording && !pending)
            stop()
    }
    // X11 repeats a key with a release followed by a press. If the
    // events arrive in separate reads Qt can miss the repeat flag.
    // Wait a frame for the matching press before restoring shortcuts.
    Timer {
        id: up
        interval: 16
        onTriggered: {
            recorder.released = true
            if (recorder.pending)
                recorder.finish()
        }
    }
    function keyUp() {
        up.restart()
    }
    function stillDown() {
        up.stop()
        released = false
    }
    function finish() {
        const bare = !(held & (Qt.ControlModifier | Qt.ShiftModifier | Qt.AltModifier | Qt.MetaModifier))
        if (bare && (logicalKey === Qt.Key_Backspace || logicalKey === Qt.Key_Delete)) {
            field.window.submit("clear", field.key)
        } else if (!bare || logicalKey !== Qt.Key_Escape) {
            field.window.submit("record", field.key, {
                scan: scan,
                ctrl: !!(held & Qt.ControlModifier),
                alt: !!(held & Qt.AltModifier),
                shift: !!(held & Qt.ShiftModifier),
                meta: !!(held & Qt.MetaModifier)
            })
        }
        stop()
    }

    // KeySequenceItem exposes completion but no start signal. Its
    // recording button is checked for both pointer and keyboard input.
    readonly property bool recording: {
        for (const control of children) {
            if (control.checkable && control.checked)
                return true
        }
        return false
    }
    onRecordingChanged: {
        if (recording)
            arm()
        else
            Qt.callLater(stopIfCanceled)
    }
    onKeySequenceModified: {
        // The application decides which shortcut to keep. Restore its
        // binding even when the native button assigns a rejected key.
        const cleared = !keySequence.toString().length
        keySequence = Qt.binding(() => field.field.sequence ?? "")
        if (scan === 0) {
            if (cleared)
                field.window.submit("clear", field.key)
            stop()
            return
        }
        pending = true
        if (released)
            finish()
    }
    Connections {
        target: recorder.field.window
        function onActiveChanged() {
            if (!target.active && target.recordingShortcut === recorder) {
                for (const control of recorder.children) {
                    if (control.checkable && control.checked)
                        control.checked = false
                }
                recorder.stop()
            }
        }
    }
}
