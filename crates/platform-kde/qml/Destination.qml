import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.components as Addons

// A browser has the same accessible name in the row and in the list.
QQC2.ItemDelegate {
    id: cell
    required property var entry
    required property var picker
    readonly property bool list: picker.view.list
    readonly property bool named: list || picker.view.names
    readonly property bool marked: !picker.quiet && picker.mark.canChoose && picker.mark.home === entry.key
    readonly property int side: picker.iconSide
    objectName: entry.key
    focusPolicy: Qt.NoFocus
    enabled: !picker.view.blocked
    highlighted: marked
    Accessible.name: [entry.label, entry.keys].filter(s => !!s).join(", ")
    Accessible.description: marked ? picker.view.filter?.found ?? "" : ""
    QQC2.ToolTip.visible: (!!entry.tooltip || nameLabel.truncated) && hovered && picker.moved
    QQC2.ToolTip.text: entry.label
    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
    onClicked: picker.choose(entry.key, picker.held())
    function showMenu() {
        if (entry.menu.length && !picker.pendingText())
            picker.menuFor(cell, entry.menu)
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: cell.showMenu()
    }
    contentItem: GridLayout {
        columns: cell.list ? 3 : 1
        rowSpacing: Kirigami.Units.smallSpacing
        columnSpacing: Kirigami.Units.mediumSpacing
        QQC2.Label {
            Layout.column: cell.list ? 2 : 0
            Layout.row: 0
            Layout.alignment: Qt.AlignCenter
            horizontalAlignment: Text.AlignHCenter
            textFormat: Text.PlainText
            text: cell.entry.keys
            color: cell.marked ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
            font: Kirigami.Theme.smallFont
        }
        Item {
            Layout.column: 0
            Layout.row: cell.list ? 0 : 1
            Layout.alignment: Qt.AlignCenter
            implicitWidth: cell.side
            implicitHeight: cell.side
            Kirigami.Icon {
                id: picture
                anchors.fill: parent
                source: cell.entry.icon === "application-x-executable"
                    ? "internet-web-browser" : cell.entry.icon
                fallback: "internet-web-browser"
            }
            Addons.Avatar {
                visible: !!cell.entry.badge
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                width: Math.max(Kirigami.Units.iconSizes.small, Math.round(cell.side * 0.46))
                height: width
                // The avatar takes the initials of the first and last
                // words. The model may already have supplied both letters.
                readonly property var badge: cell.entry.badge
                name: badge?.label ? Array.from(badge.label).join(" ") : cell.entry.name
                source: cell.entry.badge?.icon?.startsWith("file:") ? cell.entry.badge.icon : ""
                Kirigami.Theme.inherit: false
                Kirigami.Theme.backgroundColor: badge?.color ?? cell.picker.color
                color: badge?.color ? (Kirigami.ColorUtils.brightnessForColor(Kirigami.Theme.backgroundColor)
                    === Kirigami.ColorUtils.Light ? "black" : "white") : cell.picker.palette.text
            }
        }
        ColumnLayout {
            visible: cell.named
            Layout.column: cell.list ? 1 : 0
            Layout.row: cell.list ? 0 : 2
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            spacing: 0
            QQC2.Label {
                id: nameLabel
                Layout.fillWidth: true
                horizontalAlignment: cell.list ? Text.AlignLeft : Text.AlignHCenter
                textFormat: Text.PlainText
                elide: Text.ElideRight
                text: cell.entry.name
                color: cell.marked ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
            }
            QQC2.Label {
                visible: cell.list && text.length
                Layout.fillWidth: true
                text: cell.entry.detail ?? ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font: Kirigami.Theme.smallFont
                color: cell.marked ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.disabledTextColor
            }
        }
    }
}
