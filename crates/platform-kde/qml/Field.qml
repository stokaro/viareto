import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: line
    required property var window
    required property var row
    readonly property var field: row?.field ?? ({})
    readonly property string kind: field.kind ?? ""
    // A replay belongs to one frame. Assigning to the control's text
    // directly would disconnect it from the next model update.
    property string replayTicket: ""
    property string replayText: ""
    readonly property string value: replayTicket === window.view.ticket ? replayText : (field.value ?? "")
    function restore(text) {
        replayText = text
        replayTicket = window.view.ticket
    }
    readonly property string label: row?.label ?? ""
    readonly property string key: row?.key ?? ""
    readonly property bool compact: width < Kirigami.Units.gridUnit * 22
    readonly property bool multi: kind === "lines" || kind === "code"
    readonly property bool single: kind === "line" || kind === "search" || kind === "letter"
    objectName: "row/" + key
    enabled: !!row?.enabled
    visible: !!row
    spacing: Kirigami.Units.smallSpacing

    GridLayout {
        Layout.fillWidth: true
        columns: line.compact && line.kind !== "toggle" && line.kind !== "letter" ? 1 : 2
        columnSpacing: Kirigami.Units.largeSpacing
        RowLayout {
            Layout.fillWidth: true
            visible: line.label.length > 0 || line.kind === "note"
            Kirigami.Icon {
                visible: source.toString().length > 0
                source: line.row?.managed ? "object-locked" : (line.field.tone === "secondary" ? "" : (line.field.tone ?? ""))
                Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                Accessible.name: line.field.spoken ?? ""
            }
            ColumnLayout {
                Layout.fillWidth: true
                QQC2.Label {
                    Layout.fillWidth: true
                    visible: text.length > 0
                    objectName: "label/" + line.key
                    text: line.label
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
        }
        Loader {
            id: control
            visible: active
            Layout.fillWidth: line.single && line.kind !== "letter"
            Layout.preferredWidth: line.kind === "letter" ? Kirigami.Units.gridUnit * 3 : implicitWidth
            Layout.maximumWidth: Kirigami.Units.gridUnit * (line.single ? 22 : 17)
            active: !!sourceComponent
            sourceComponent: {
                switch (line.kind) {
                    case "choice": return choice
                    case "toggle": return toggle
                    case "time": return clock
                    case "record": return record
                    case "line":
                    case "letter":
                    case "search": return input
                    default: return null
                }
            }
        }
    }

    Loader {
        Layout.fillWidth: true
        visible: active
        active: line.multi
        sourceComponent: multiText
    }
    QQC2.TextArea {
        Layout.fillWidth: true
        visible: line.kind === "value"
        readOnly: true
        selectByMouse: true
        Accessible.name: line.label
        text: visible ? line.field.text : ""
        textFormat: TextEdit.PlainText
        wrapMode: TextEdit.Wrap
        font.family: line.field.code ? "monospace" : Kirigami.Theme.defaultFont.family
    }
    // A row of an item can have controls, but never a list of its own.
    Loader {
        id: list
        Layout.fillWidth: true
        visible: active
        active: line.kind === "items"
        source: active ? "LineItems.qml" : ""
        onLoaded: item.line = line
    }
    Flow {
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
        text: line.row?.help ?? ""
        textFormat: Text.PlainText
        color: Kirigami.Theme.disabledTextColor
        wrapMode: Text.Wrap
    }
    QQC2.Label {
        Layout.fillWidth: true
        visible: text.length > 0
        text: line.row?.problem ?? ""
        textFormat: Text.PlainText
        color: Kirigami.Theme.negativeTextColor
        wrapMode: Text.Wrap
    }

    Component {
        id: toggle
        QQC2.Switch {
            objectName: line.key
            Accessible.name: line.label
            Accessible.description: line.row?.help ?? ""
            checked: !!line.field.on
            onToggled: line.window.submit("toggle", line.key, checked)
        }
    }
    Component {
        id: choice
        QQC2.ComboBox {
            id: options
            objectName: line.key
            Accessible.name: line.label
            Accessible.description: line.row?.help ?? ""
            model: line.field.options ?? []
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
                contentItem: ColumnLayout {
                    QQC2.Label {
                        Layout.fillWidth: true
                        text: modelData.group ?? ""
                        visible: text.length > 0
                        font.bold: true
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                    }
                    RowLayout {
                        Kirigami.Icon {
                            visible: !!modelData.icon
                            source: modelData.icon
                            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                        }
                        QQC2.Label {
                            Layout.fillWidth: true
                            text: modelData.label
                            wrapMode: Text.Wrap
                            textFormat: Text.PlainText
                        }
                        Kirigami.Icon {
                            visible: !!modelData.badge?.icon
                            source: modelData.badge?.icon ?? ""
                            Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                            Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                        }
                        QQC2.Label {
                            visible: text.length > 0
                            text: modelData.badge?.label ?? ""
                            textFormat: Text.PlainText
                            color: modelData.badge?.color ?? Kirigami.Theme.textColor
                        }
                    }
                }
            }
            onActivated: function(index) {
                if (model[index]?.enabled)
                    line.window.submit("choose", line.key, model[index].key)
            }
        }
    }
    Component {
        id: input
        QQC2.TextField {
            objectName: line.key
            readonly property string editingKey: objectName
            readonly property string requestedText: line.field.value ?? ""
            function restore(text) { line.restore(text) }
            Accessible.name: line.label
            Accessible.description: line.row?.help ?? ""
            placeholderText: line.field.example ?? ""
            text: line.value
            selectByMouse: true
            maximumLength: line.kind === "letter" ? 1 : 32767
            onTextEdited: line.window.submit("type", line.key, text)
        }
    }
    Component {
        id: multiText
        QQC2.ScrollView {
            clip: true
            implicitHeight: Kirigami.Units.gridUnit * ((line.field.lines ?? 1) + 1)
            QQC2.TextArea {
                objectName: line.key
                readonly property string editingKey: objectName
                readonly property string requestedText: line.field.value ?? ""
                function restore(text) { line.restore(text) }
                Accessible.name: line.label
                Accessible.description: line.row?.help ?? ""
                placeholderText: line.field.example ?? ""
                text: line.value
                selectByMouse: true
                textFormat: TextEdit.PlainText
                font.family: line.kind === "code" ? "monospace" : Kirigami.Theme.defaultFont.family
                wrapMode: line.kind === "code" ? TextEdit.NoWrap : TextEdit.Wrap
                inputMethodHints: line.kind === "code" ? Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase : Qt.ImhNone
                onTextChanged: {
                    if (activeFocus && text !== line.field.value)
                        line.window.submit("type", line.key, text)
                }
            }
        }
    }
    Component {
        id: clock
        QQC2.SpinBox {
            objectName: line.key
            Accessible.name: line.label
            Accessible.description: line.row?.help ?? ""
            from: 0
            to: 24 * 60 - 1
            editable: true
            wrap: true
            value: line.field.minutes ?? 0
            textFromValue: function(minutes, locale) {
                return new Date(2000, 0, 1, Math.floor(minutes / 60), minutes % 60).toLocaleTimeString(locale, Locale.ShortFormat)
            }
            valueFromText: function(text, locale) {
                const time = Date.fromLocaleTimeString(locale, text, Locale.ShortFormat)
                return isNaN(time.getTime()) ? value : (time.getHours() * 60 + time.getMinutes())
            }
            validator: RegularExpressionValidator { regularExpression: /.+/ }
            onValueModified: line.window.submit("time", line.key, value)
        }
    }
    Component {
        id: record
        Recorder { field: line }
    }
}
