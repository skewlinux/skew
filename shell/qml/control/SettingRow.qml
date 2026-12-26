import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

// Label on the left, control(s) on the right.
RowLayout {
    property alias label: rowLabel.text
    default property alias control: holder.data
    Layout.fillWidth: true
    spacing: Forma.space4
    Text {
        id: rowLabel
        Layout.preferredWidth: 140
        Layout.alignment: Qt.AlignTop | Qt.AlignLeft
        Layout.topMargin: Forma.space2
        wrapMode: Text.Wrap
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodyLarge
        color: Forma.onSurface
    }
    Item {
        id: holder
        Layout.fillWidth: true
        implicitHeight: childrenRect.height
        // Not childrenRect.width: the row must follow the window, so a wide
        // control wraps (Flow, width: parent.width) instead of being cut off.
        implicitWidth: 0
    }
}
