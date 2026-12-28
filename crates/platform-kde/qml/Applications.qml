import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// A rule needs the desktop entry, not a command typed in an open-with
// dialog. Keep only the apps that the running desktop shows to the user.
QQC2.Dialog {
    id: picker
    required property var window
    readonly property var description: window.view.dialog
    readonly property var matches: {
        const term = search.text.trim().toLocaleLowerCase()
        return (description?.apps ?? []).filter(entry => entry.label.toLocaleLowerCase().includes(term))
    }
    parent: window.contentItem
    anchors.centerIn: parent
    modal: true
    focus: true
    title: description?.title ?? ""
    width: Math.min(parent.width - Kirigami.Units.largeSpacing * 2, Kirigami.Units.gridUnit * 26)
    height: Math.min(parent.height - Kirigami.Units.largeSpacing * 2, Kirigami.Units.gridUnit * 29)
    closePolicy: QQC2.Popup.CloseOnEscape
    standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
    function choose() {
        const entry = matches[apps.currentIndex]
        if (entry)
            window.submit("file", description.key, entry.path)
    }
    onAccepted: choose()
    onRejected: window.submit("close")
    Component.onCompleted: {
        const button = standardButton(QQC2.Dialog.Ok)
        button.text = description.accept
        button.enabled = Qt.binding(() => apps.currentIndex >= 0)
        open()
        search.forceActiveFocus()
    }

    contentItem: ColumnLayout {
        Kirigami.SearchField {
            id: search
            objectName: "appSearch"
            Layout.fillWidth: true
            Accessible.name: picker.title
            onTextChanged: apps.currentIndex = apps.count > 0 ? 0 : -1
            Keys.onDownPressed: apps.forceActiveFocus()
            autoAccept: false
            Keys.onReturnPressed: if (apps.currentIndex >= 0) picker.accept()
            Keys.onEnterPressed: if (apps.currentIndex >= 0) picker.accept()
        }
        QQC2.ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true
            ListView {
                id: apps
                objectName: "apps"
                model: picker.matches
                Keys.onReturnPressed: if (currentIndex >= 0) picker.accept()
                delegate: QQC2.ItemDelegate {
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    highlighted: ListView.isCurrentItem
                    objectName: "app/" + modelData.label
                    Accessible.name: modelData.label
                    contentItem: RowLayout {
                        Kirigami.Icon {
                            Layout.preferredHeight: Kirigami.Units.iconSizes.medium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                            source: modelData.icon
                        }
                        QQC2.Label {
                            Layout.fillWidth: true
                            text: modelData.label
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                        }
                    }
                    onClicked: apps.currentIndex = index
                    onDoubleClicked: {
                        apps.currentIndex = index
                        picker.accept()
                    }
                }
            }
        }
    }
}
