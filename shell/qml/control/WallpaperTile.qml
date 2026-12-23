import QtQuick
import QtQuick.Window
import Skew.Forma 1.0

// One wallpaper in the Appearance picker: thumbnail (decoded at tile size, so
// 48 2K images stay cheap), name, hover state layer, selected ring + check.
Item {
    id: tile

    property url source
    property string label: ""
    property bool selected: false
    signal clicked()

    implicitHeight: thumb.height + Forma.space2 + name.implicitHeight
    Accessible.role: Accessible.RadioButton
    Accessible.name: label
    Accessible.checked: selected
    activeFocusOnTab: true
    Keys.onSpacePressed: tile.clicked()
    Keys.onReturnPressed: tile.clicked()

    readonly property real _radius: Forma.radius("md", thumb.width, thumb.height)

    Item {
        id: thumb
        width: parent.width
        height: width * 9 / 16

        Rectangle {
            anchors.fill: parent
            radius: tile._radius
            color: Forma.surfaceContainerHigh
        }

        Image {
            anchors.fill: parent
            source: tile.source
            sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
        }

        // Rounds the image's corners without an effect pass: a ring in the page
        // colour hides what lies outside the rounded rectangle.
        Rectangle {
            readonly property real cover: Forma.space3
            x: -cover
            y: -cover
            width: parent.width + cover * 2
            height: parent.height + cover * 2
            radius: tile._radius + cover
            color: "transparent"
            border.width: cover
            border.color: Forma.surface
        }

        Rectangle {
            anchors.fill: parent
            radius: tile._radius
            color: Forma.withAlpha(Forma.onSurface, mouse.pressed ? 0.16 : (mouse.containsMouse ? 0.08 : 0))
        }

        Rectangle {
            anchors.fill: parent
            radius: tile._radius
            color: "transparent"
            border.width: tile.selected ? 3 : (tile.activeFocus ? 2 : 1)
            border.color: tile.selected ? Forma.primary
                        : tile.activeFocus ? Forma.secondary
                        : Forma.withAlpha(Forma.outlineVariant, 0.6)
        }

        Rectangle {
            visible: tile.selected
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Forma.space2
            width: Forma.space6
            height: width
            radius: width / 2
            color: Forma.primary
            Text {
                anchors.centerIn: parent
                text: "✓"
                font.family: Forma.fontFamily
                font.pixelSize: Forma.labelLarge
                font.weight: Font.Bold
                color: Forma.onPrimary
            }
        }
    }

    Text {
        id: name
        anchors.top: thumb.bottom
        anchors.topMargin: Forma.space2
        width: parent.width
        text: tile.label
        elide: Text.ElideRight
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodySmall
        color: tile.selected ? Forma.onSurface : Forma.onSurfaceVariant
    }

    MouseArea {
        id: mouse
        anchors.fill: thumb
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: tile.clicked()
    }
}
