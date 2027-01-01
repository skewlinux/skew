import QtQuick
import Skew.Forma 1.0

// The icon of the application behind a window or dock entry. Shows a neutral
// outlined tile when neither the app nor the icon theme has one.
Item {
    id: root

    property string appId: ""
    property int size: Forma.space4
    // Minimized windows.
    property bool dimmed: false
    readonly property bool loaded: image.status === Image.Ready

    implicitWidth: size
    implicitHeight: size
    opacity: dimmed ? 0.38 : 1.0

    Image {
        id: image
        anchors.fill: parent
        source: root.appId !== "" ? "image://appicon/" + encodeURIComponent(root.appId)
                                      + "?revision=" + appIcons.revision : ""
        sourceSize: Qt.size(root.size * Screen.devicePixelRatio, root.size * Screen.devicePixelRatio)
        fillMode: Image.PreserveAspectFit
        smooth: true
    }

    Rectangle {
        visible: !root.loaded
        anchors.fill: parent
        anchors.margins: 1
        radius: Forma.radius("xs", width, height)
        color: "transparent"
        border.width: 1.5
        border.color: Forma.outline
    }
}
