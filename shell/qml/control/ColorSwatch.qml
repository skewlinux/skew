import QtQuick
import Skew.Forma 1.0

// An accent seed in the Appearance page: a filled circle, ringed when selected.
Item {
    id: swatch

    property color color
    property string name: ""
    property bool selected: false
    signal clicked()

    implicitWidth: Forma.space8
    implicitHeight: Forma.space8
    Accessible.role: Accessible.RadioButton
    Accessible.name: name
    Accessible.checked: selected
    activeFocusOnTab: true
    Keys.onSpacePressed: swatch.clicked()
    Keys.onReturnPressed: swatch.clicked()

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: "transparent"
        border.width: 2
        border.color: swatch.selected ? Forma.onSurface
                    : swatch.activeFocus ? Forma.secondary
                    : mouse.containsMouse ? Forma.outline : "transparent"
    }

    Rectangle {
        anchors.centerIn: parent
        width: parent.width - Forma.space2
        height: width
        radius: width / 2
        color: swatch.color
        opacity: swatch.enabled ? 1 : 0.38
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: swatch.clicked()
    }
}
