import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

// Section heading on a Skew Control page, with an optional one-line detail.
ColumnLayout {
    property alias text: title.text
    property string detail: ""
    Layout.fillWidth: true
    Layout.topMargin: Forma.space2
    spacing: Forma.space1
    Text {
        id: title
        font.family: Forma.fontFamily
        font.pixelSize: Forma.titleMedium
        font.weight: Font.DemiBold
        color: Forma.onSurface
    }
    Text {
        visible: text !== ""
        text: parent.detail
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodySmall
        color: Forma.onSurfaceVariant
    }
}
