import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Skew.Forma 1.0
import "../components"
import "../control"

// No project open: what to do next, or why the chosen folder did not open.
Item {
    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - Forma.space6 * 2, 480)
        spacing: Forma.space4

        Image {
            Layout.alignment: Qt.AlignHCenter
            visible: Studio.error === ""
            source: "image://skew/bird"
            sourceSize: Qt.size(Forma.space8 * 3, Forma.space8 * 3)
            fillMode: Image.PreserveAspectFit
        }
        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: Studio.path === "" ? "Open a project folder, or make one a project."
                                     : Studio.path
            font.family: Forma.fontFamily
            font.pixelSize: Forma.bodyLarge
            color: Forma.onSurfaceVariant
        }
        ErrorBanner { message: Studio.error }
        RowLayout {
            visible: Studio.path !== "" && Studio.error !== ""
            Layout.alignment: Qt.AlignHCenter
            spacing: Forma.space2
            FormaButton {
                variant: "tonal"
                text: "New project here…"
                enabled: Studio.busy === ""
                onClicked: Window.window.askNewProject("file://" + encodeURI(Studio.path).replace(/#/g, "%23").replace(/\?/g, "%3F"))
            }
            FormaButton {
                variant: "text"
                text: "Forget"
                enabled: Studio.busy === ""
                onClicked: Studio.forget(Studio.path)
            }
        }
    }
}
