import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: line
    required property var window
    required property var row
    readonly property var field: row.field
    readonly property string kind: field.kind
    enabled: row.enabled
    spacing: Kirigami.Units.smallSpacing

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Icon {
            visible: source.toString().length > 0
            source: line.row.managed ? "object-locked" : (line.field.tone === "secondary" ? "" : (line.field.tone ?? ""))
            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
            Accessible.name: line.field.spoken ?? ""
        }
        ColumnLayout {
            Layout.fillWidth: true
            QQC2.Label {
                Layout.fillWidth: true
                visible: text.length > 0
                text: line.row.label
                textFormat: Text.PlainText
                font.bold: line.kind === "note"
                wrapMode: Text.Wrap
            }
            QQC2.Label {
                Layout.fillWidth: true
                visible: text.length > 0
                text: line.kind === "note" ? line.field.text : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }
        }
        Loader {
            active: line.kind === "choice" || line.kind === "toggle"
            visible: active
            Layout.maximumWidth: Kirigami.Units.gridUnit * 16
            sourceComponent: line.kind === "choice" ? choice : toggle
        }
    }
    QQC2.TextArea {
        Layout.fillWidth: true
        visible: line.kind === "value"
        readOnly: true
        selectByMouse: true
        Accessible.name: line.row.label
        text: visible ? line.field.text : ""
        textFormat: TextEdit.PlainText
        wrapMode: TextEdit.Wrap
        font.family: line.field.code ? "monospace" : Kirigami.Theme.defaultFont.family
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing
        visible: actions.count > 0
        Repeater {
            id: actions
            model: line.field.buttons ?? []
            delegate: ActionButton {
                required property var modelData
                actionData: modelData
                window: line.window
            }
        }
    }
    QQC2.Label {
        Layout.fillWidth: true
        visible: text.length > 0
        text: line.row.help ?? ""
        textFormat: Text.PlainText
        color: Kirigami.Theme.disabledTextColor
        wrapMode: Text.Wrap
    }
    QQC2.Label {
        Layout.fillWidth: true
        visible: text.length > 0
        text: line.row.problem ?? ""
        textFormat: Text.PlainText
        color: Kirigami.Theme.negativeTextColor
        wrapMode: Text.Wrap
    }

    Component {
        id: toggle
        QQC2.Switch {
            objectName: line.row.key
            Accessible.name: line.row.label
            Accessible.description: line.row.help ?? ""
            checked: line.field.on
            onToggled: line.window.submit("toggle", line.row.key, checked)
        }
    }
    Component {
        id: choice
        QQC2.ComboBox {
            id: options
            objectName: line.row.key
            Accessible.name: line.row.label
            Accessible.description: line.row.help ?? ""
            model: line.field.options
            textRole: "label"
            currentIndex: line.field.index ?? -1
            implicitContentWidthPolicy: QQC2.ComboBox.WidestText
            delegate: QQC2.ItemDelegate {
                required property var modelData
                required property int index
                width: options.width
                text: modelData.label
                enabled: modelData.enabled
                highlighted: index === options.highlightedIndex
                icon.name: modelData.icon
            }
            onActivated: function(index) {
                if (model[index].enabled)
                    line.window.submit("choose", line.row.key, model[index].key)
            }
        }
    }
}
