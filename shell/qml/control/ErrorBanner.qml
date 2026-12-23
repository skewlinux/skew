import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// A service is unreachable or refused a change: say so plainly, in place.
FormaSurface {
    id: banner
    property string message: ""
    visible: message !== ""
    Layout.fillWidth: true
    implicitHeight: label.implicitHeight + Forma.space3 * 2
    level: 0
    fillColor: Forma.errorContainer
    borderWidth: 0
    Text {
        id: label
        x: Forma.space3
        y: Forma.space3
        width: banner.width - Forma.space3 * 2
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: banner.message
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodyMedium
        color: Forma.onErrorContainer
    }
}
