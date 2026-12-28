import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ApplicationWindow {
    id: root
    required property var controller
    required property var view
    readonly property bool multiplePages: view.pages.length > 1

    title: view.title
    objectName: view.surface
    width: Kirigami.Units.gridUnit * (multiplePages ? 47 : 36)
    height: Kirigami.Units.gridUnit * (multiplePages ? 34 : 28)
    minimumWidth: Kirigami.Units.gridUnit * 23
    minimumHeight: Kirigami.Units.gridUnit * 16
    LayoutMirroring.enabled: view.rtl
    LayoutMirroring.childrenInherit: true

    function submit(action, key, value) {
        controller.respond(JSON.stringify({ticket: view.ticket, action: action, key: key, value: value}))
    }
    onClosing: function(event) {
        event.accepted = false
        submit("close")
    }

    Component.onCompleted: {
        if (multiplePages)
            globalDrawer = sidePanel.createObject(root)
    }
    Component {
        id: sidePanel
        Kirigami.OverlayDrawer {
            id: navigation
            modal: root.width < Kirigami.Units.gridUnit * 38
            drawerOpen: !modal
            handleVisible: modal
            edge: Qt.LeftEdge
            width: Kirigami.Units.gridUnit * 12
            contentItem: ListView {
                clip: true
                model: root.view.pages
                delegate: QQC2.ItemDelegate {
                    required property var modelData
                    width: ListView.view.width
                    objectName: modelData.key
                    highlighted: modelData.key === root.view.page
                    text: modelData.label
                    icon.name: modelData.icon
                    onClicked: {
                        if (navigation.modal)
                            navigation.close()
                        root.submit("press", modelData.key)
                    }
                }
            }
        }
    }

    pageStack.initialPage: Kirigami.ScrollablePage {
        title: root.view.heading
        ColumnLayout {
            spacing: Kirigami.Units.largeSpacing
            Repeater {
                model: root.view.sections
                delegate: ColumnLayout {
                    id: section
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.largeSpacing
                    Kirigami.Heading {
                        Layout.fillWidth: true
                        level: 2
                        visible: text.length > 0
                        text: section.modelData.title ?? ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                    Repeater {
                        model: section.modelData.rows
                        delegate: Field {
                            required property var modelData
                            row: modelData
                            window: root
                            Layout.fillWidth: true
                        }
                    }
                    QQC2.Label {
                        Layout.fillWidth: true
                        visible: text.length > 0
                        text: section.modelData.note ?? ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    footer: QQC2.DialogButtonBox {
        visible: root.view.buttons.length > 0
        Repeater {
            model: root.view.buttons
            delegate: ActionButton {
                required property var modelData
                actionData: modelData
                window: root
            }
        }
    }
}
