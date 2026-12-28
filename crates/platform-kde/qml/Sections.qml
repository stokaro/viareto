import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: body
    required property var window
    required property var sections
    spacing: Kirigami.Units.largeSpacing

    Repeater {
        model: body.sections.length
        delegate: ColumnLayout {
            id: section
            required property int index
            readonly property var group: body.sections[index]
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            Kirigami.Heading {
                Layout.fillWidth: true
                level: 2
                visible: text.length > 0
                text: section.group?.title ?? ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }
            Repeater {
                model: section.group?.rows.length ?? 0
                delegate: Field {
                    required property int index
                    row: section.group?.rows[index] ?? null
                    window: body.window
                    Layout.fillWidth: true
                }
            }
            QQC2.Label {
                Layout.fillWidth: true
                visible: text.length > 0
                text: section.group?.note ?? ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }
        }
    }
}
