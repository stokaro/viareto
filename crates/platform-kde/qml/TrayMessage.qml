import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// A message from the panel has no application window behind it.
QQC2.ApplicationWindow {
    id: root
    required property var owner
    readonly property var view: owner.view
    readonly property int pad: Kirigami.Units.largeSpacing
    flags: Qt.Dialog
    objectName: view.surface
    title: view.dialog?.title ?? ""
    visible: !!view.dialog
    width: Math.min(Screen.desktopAvailableWidth, Kirigami.Units.gridUnit * 29)
    height: Math.min(Screen.desktopAvailableHeight * 0.7,
                     content.implicitHeight + 4 * pad + answers.implicitHeight)
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true
    Component.onCompleted: requestActivate()
    function submit(action, key) { owner.submit(action, key) }
    onClosing: function(event) {
        event.accepted = false
        submit("close")
    }
    Shortcut {
        sequence: "Escape"
        onActivated: root.submit("close")
    }

    QQC2.ScrollView {
        id: textArea
        anchors.fill: parent
        anchors.margins: root.pad
        contentWidth: availableWidth
        clip: true
        RowLayout {
            id: content
            width: textArea.availableWidth
            spacing: root.pad
            Kirigami.Icon {
                source: root.view.dialog?.tone ?? ""
                visible: source.toString().length > 0
                Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                Layout.alignment: Qt.AlignTop
            }
            QQC2.Label {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                Layout.alignment: Qt.AlignVCenter
                textFormat: Text.PlainText
                text: root.view.dialog?.text ?? ""
                wrapMode: Text.Wrap
            }
        }
    }
    footer: QQC2.DialogButtonBox {
        id: answers
        Repeater {
            model: root.view.dialog?.buttons ?? []
            delegate: ActionButton {
                required property var modelData
                window: root
                actionData: modelData
                inDialog: true
            }
        }
    }
}
