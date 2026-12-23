import QtQuick
import Skew.Forma 1.0

Item {
    id: root

    property string text: ""
    property bool shown: false

    FormaSpring {
        id: showSpring
        target: root.shown ? 1.0 : 0.0
        preset: "snappy"
    }

    implicitWidth: label.implicitWidth + Forma.space2 * 2
    implicitHeight: label.implicitHeight + Forma.space1 * 2
    opacity: showSpring.value
    visible: opacity > 0.01

    FormaSurface {
        anchors.fill: parent
        level: 2
        cornerToken: "xs"
        fillColor: Forma.inverseSurface
        borderWidth: 0
        innerPadding: 0

        Text {
            id: label
            anchors.centerIn: parent
            text: root.text
            font.family: Forma.fontFamily
            font.pixelSize: Forma.bodySmall
            color: Forma.inverseOnSurface
        }
    }
}
