import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

QQC2.Dialog {
    id: question
    required property var window
    readonly property var dataForDialog: window.view.dialog
    parent: window.contentItem
    anchors.centerIn: parent
    modal: true
    focus: true
    title: dataForDialog?.title ?? ""
    width: Math.min(parent.width - Kirigami.Units.largeSpacing * 2, Kirigami.Units.gridUnit * 33)
    height: Math.min(parent.height - Kirigami.Units.largeSpacing * 2, implicitHeight)
    closePolicy: QQC2.Popup.CloseOnEscape
    onRejected: window.submit("close")
    Component.onCompleted: open()

    contentItem: QQC2.ScrollView {
        id: scroller
        clip: true
        contentWidth: availableWidth
        implicitHeight: content.implicitHeight
        ColumnLayout {
            id: content
            width: scroller.availableWidth
            RowLayout {
                Layout.fillWidth: true
                visible: question.dataForDialog?.kind === "alert"
                Kirigami.Icon {
                    source: question.dataForDialog?.tone ?? ""
                    visible: source.toString().length > 0
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                    Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: question.dataForDialog?.text ?? ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                }
            }
            Sections {
                Layout.fillWidth: true
                sections: question.dataForDialog?.sections ?? []
                window: question.window
            }
        }
    }

    // Only the application can dismiss a question. Parenting the
    // button box directly to Dialog also emits a second rejection on Cancel.
    footer: Item {
        implicitHeight: answers.implicitHeight
        QQC2.DialogButtonBox {
            id: answers
            anchors.fill: parent
            Repeater {
                model: question.dataForDialog?.buttons ?? []
                delegate: ActionButton {
                    required property var modelData
                    window: question.window
                    actionData: modelData
                    inDialog: true
                }
            }
        }
    }
}
