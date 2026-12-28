import QtQuick
import QtQuick.Controls as QQC2

QQC2.Button {
    id: control
    required property var actionData
    required property var window
    property bool inDialog: false
    objectName: actionData.key
    text: actionData.label
    icon.name: actionData.icon
    display: actionData.onlyIcon && icon.name ? QQC2.AbstractButton.IconOnly : QQC2.AbstractButton.TextBesideIcon
    Accessible.name: text
    highlighted: actionData.primary
    flat: actionData.link
    enabled: actionData.enabled
    QQC2.DialogButtonBox.buttonRole: {
        if (actionData.primary)
            return QQC2.DialogButtonBox.AcceptRole
        if (actionData.cancel)
            return QQC2.DialogButtonBox.RejectRole
        if (actionData.destructive)
            return QQC2.DialogButtonBox.DestructiveRole
        return QQC2.DialogButtonBox.ActionRole
    }
    QQC2.ToolTip.visible: hovered && display === QQC2.AbstractButton.IconOnly
    QQC2.ToolTip.text: text
    function send() { window.submit("press", actionData.key) }
    onClicked: send()
    Shortcut {
        sequence: control.actionData.sequence ?? (control.actionData.primary ? "Return" : "")
        enabled: control.enabled && control.visible && control.inDialog === !!control.window.view.dialog
        onActivated: control.send()
    }
}
