import QtQuick
import QtQuick.Controls as QQC2

QQC2.Button {
    required property var actionData
    required property var window
    objectName: actionData.key
    text: actionData.label
    icon.name: actionData.icon
    highlighted: actionData.primary
    flat: actionData.link
    enabled: actionData.enabled
    onClicked: window.submit("press", actionData.key)
}
