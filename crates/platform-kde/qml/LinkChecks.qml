import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: group
    required property var picker
    readonly property var waiting: picker.view.waiting
    readonly property var always: picker.view.always
    readonly property int unit: Kirigami.Units.gridUnit
    spacing: Kirigami.Units.smallSpacing

    component Mark: QQC2.CheckBox {
        id: check
        required property var dataItem
        property string detail: ""
        objectName: dataItem?.key ?? ""
        text: dataItem?.label ?? ""
        Accessible.name: detail ? text + ", " + detail : text
        focusPolicy: Qt.ClickFocus
        tristate: dataItem?.on === null
        checkState: tristate ? Qt.PartiallyChecked : dataItem?.on ? Qt.Checked : Qt.Unchecked
        nextCheckState: function() {
            return checkState === Qt.Checked ? Qt.Unchecked : Qt.Checked
        }
        onClicked: group.picker.toggle(dataItem, checked)
        onActiveFocusChanged: if (activeFocus) group.picker.focused(objectName)
        Keys.onPressed: event => group.picker.pressed(event)
        Keys.onReleased: event => group.picker.released(event)
        contentItem: ColumnLayout {
            spacing: 0
            LayoutMirroring.childrenInherit: true
            QQC2.Label {
                Layout.fillWidth: true
                leftPadding: check.mirrored ? 0 : check.indicator.width + check.spacing
                rightPadding: check.mirrored ? check.indicator.width + check.spacing : 0
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                text: check.text
            }
            QQC2.Label {
                Layout.fillWidth: true
                visible: text.length
                leftPadding: check.mirrored ? 0 : check.indicator.width + check.spacing
                rightPadding: check.mirrored ? check.indicator.width + check.spacing : 0
                text: check.detail
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font: Kirigami.Theme.smallFont
                color: Kirigami.Theme.disabledTextColor
            }
        }
        QQC2.ToolTip.visible: hovered && group.picker.moved && text.length > 40
        QQC2.ToolTip.text: text
        QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
    }

    Mark {
        visible: !!group.always
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        dataItem: group.always?.check
        detail: group.always?.detail ?? ""
    }

    Kirigami.Separator {
        Layout.fillWidth: true
        visible: !!group.waiting
    }
    Mark {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        visible: !!group.waiting
        dataItem: group.waiting?.all
    }
    QQC2.ScrollView {
        id: scroll
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.preferredHeight: Math.min(7 * group.unit * 2.5, lines.implicitHeight)
        Layout.fillHeight: true
        visible: !!group.waiting
        clip: true
        contentWidth: availableWidth
        QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff
        Column {
            id: lines
            width: scroll.availableWidth - scroll.QQC2.ScrollBar.vertical.width
            Repeater {
                model: group.waiting?.links.length ?? 0
                delegate: Mark {
                    required property int index
                    readonly property var line: group.waiting?.links[index]
                    width: lines.width
                    height: Math.max(implicitHeight, group.unit * 2.5)
                    dataItem: line?.check
                    detail: line?.detail ?? ""
                    onActiveFocusChanged: {
                        if (!activeFocus)
                            return
                        const area = scroll.contentItem
                        if (y < area.contentY)
                            area.contentY = y
                        else if (y + height > area.contentY + area.height)
                            area.contentY = y + height - area.height
                    }
                }
            }
        }
    }
    RowLayout {
        Layout.fillWidth: true
        visible: !!group.waiting && buttons.count > 0
        Repeater {
            id: buttons
            model: group.waiting?.buttons ?? []
            delegate: QQC2.Button {
                required property var modelData
                objectName: modelData.key
                text: modelData.label
                enabled: modelData.enabled
                focusPolicy: Qt.ClickFocus
                onClicked: group.picker.action(modelData.key)
                onActiveFocusChanged: if (activeFocus) group.picker.focused(objectName)
                Keys.onPressed: event => group.picker.pressed(event)
                Keys.onReleased: event => group.picker.released(event)
            }
        }
        Item { Layout.fillWidth: true }
    }
}
