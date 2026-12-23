import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Skew.Forma 1.0

// Scrolling page with a headline; children stack in a column.
Item {
    id: page
    property string title: ""
    default property alias content: column.data

    Flickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.implicitHeight + Forma.space6 * 2
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {
            policy: ScrollBar.AsNeeded
            width: Forma.space2
            background: Item {}
            contentItem: Rectangle {
                radius: Forma.radius("full", width, height)
                color: Forma.withAlpha(Forma.onSurfaceVariant, 0.35)
            }
        }
        ColumnLayout {
            id: column
            x: Forma.space6
            y: Forma.space6
            width: flick.width - Forma.space6 * 2
            spacing: Forma.space6
            Text {
                text: page.title
                font.family: Forma.fontFamily
                font.pixelSize: Forma.headlineSize
                color: Forma.onSurface
            }
        }
    }
}
