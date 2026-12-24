import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// One entry in a list on a system page (a network, a device, a sound output):
// title and detail on the left, controls (buttons) on the right.
FormaSurface {
    id: card
    property string title: ""
    property string detail: ""
    property bool highlighted: false
    default property alias actions: actionRow.data
    Layout.fillWidth: true
    implicitHeight: Math.max(row.implicitHeight, Forma.space8) + Forma.space3 * 2
    level: highlighted ? 2 : 1
    borderColor: highlighted ? Forma.primary : Forma.outlineVariant
    RowLayout {
        id: row
        anchors.fill: parent
        anchors.margins: Forma.space3
        spacing: Forma.space3
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                text: card.title
                elide: Text.ElideRight
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyLarge
                font.weight: card.highlighted ? Font.DemiBold : Font.Normal
                color: Forma.onSurface
            }
            Text {
                Layout.fillWidth: true
                visible: text !== ""
                text: card.detail
                elide: Text.ElideRight
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodySmall
                color: Forma.onSurfaceVariant
            }
        }
        RowLayout {
            id: actionRow
            spacing: Forma.space2
        }
    }
}
