import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Studio's one modal question: a confirmation, or the details of a new or
// restored project. Escape and Cancel leave everything as it was.
FocusScope {
    id: root

    property string kind: ""
    property string heading: ""
    property string body: ""
    property string action: ""
    property var data_: ({})
    readonly property bool open: kind !== ""
    readonly property var allToolchains: ["rust", "go", "node", "python"]
    property var chosen: []

    signal confirmed(string kind, var data, string name, var toolchains)

    function ask(newKind, newHeading, newBody, newAction, newData) {
        heading = newHeading
        body = newBody
        action = newAction
        data_ = newData
        chosen = []
        nameField.text = newData.name !== undefined ? newData.name : ""
        kind = newKind
        forceActiveFocus()
        if (nameField.visible)
            Qt.callLater(nameField.focusInput)
    }
    function accept() {
        const k = kind, d = data_, name = nameField.text, picked = chosen
        kind = ""
        confirmed(k, d, name, picked)
    }

    visible: open
    z: 10
    Keys.onEscapePressed: kind = ""

    FormaSpring {
        id: appear
        target: root.open ? 1 : 0
        preset: "snappy"
    }

    Rectangle {
        anchors.fill: parent
        color: Forma.withAlpha(Forma.scrim, 0.4)
        opacity: appear.value
        MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: function(wheel) {} }
    }

    FormaSurface {
        anchors.centerIn: parent
        width: Math.min(parent.width - Forma.space6 * 2, 440)
        height: column.implicitHeight + Forma.space6 * 2
        level: 3
        cornerToken: "lg"
        opacity: appear.value
        scale: 0.96 + 0.04 * appear.value

        ColumnLayout {
            id: column
            x: Forma.space6
            y: Forma.space6
            width: parent.width - Forma.space6 * 2
            spacing: Forma.space4

            Text {
                text: root.heading
                font.family: Forma.fontFamily
                font.pixelSize: Forma.titleLarge
                color: Forma.onSurface
            }
            Text {
                Layout.fillWidth: true
                text: root.body
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: Forma.onSurfaceVariant
            }
            FormaTextField {
                id: nameField
                visible: root.kind === "new" || root.kind === "restore"
                Layout.fillWidth: true
                placeholderText: root.kind === "new" ? "Project name" : "Folder name"
                onAccepted: root.accept()
                onEscapePressed: root.kind = ""
            }
            Flow {
                visible: root.kind === "new"
                Layout.fillWidth: true
                spacing: Forma.space4
                Repeater {
                    // Rebuilt with each question, so no box stays ticked.
                    model: root.kind === "new" ? root.allToolchains : []
                    FormaCheckbox {
                        text: modelData
                        onToggled: function(checked) {
                            root.chosen = root.allToolchains.filter(
                                t => t === modelData ? checked : root.chosen.indexOf(t) >= 0)
                        }
                    }
                }
            }
            Text {
                visible: root.kind === "new"
                Layout.fillWidth: true
                text: "With none ticked, skew detects them from the files in the folder."
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodySmall
                color: Forma.onSurfaceVariant
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Forma.space2
                FormaButton {
                    variant: "text"
                    text: "Cancel"
                    onClicked: root.kind = ""
                }
                FormaButton {
                    text: root.action
                    enabled: !nameField.visible || nameField.text !== ""
                    onClicked: root.accept()
                }
            }
        }
    }
}
