import QtQuick
import org.kde.kquickcontrols as KQuickControls

KQuickControls.KeySequenceItem {
    id: recorder
    required property var field
    property int scan: 0
    property int held: 0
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
        field.window.recordingShortcut = recorder
    }
    function stop() {
        if (field.window.recordingShortcut === recorder)
            field.window.recordingShortcut = null
        scan = 0
        held = 0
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
            Qt.callLater(stop)
    }
    // KDE reports completion before the change, and can complete
    // without changing anything, for instance on Escape.
    onCaptureFinished: Qt.callLater(stop)
    onKeySequenceModified: {
        if (!keySequence.toString().length) {
            field.window.submit("clear", field.key)
        } else if (scan !== 0) {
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
}
