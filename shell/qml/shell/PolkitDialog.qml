import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// polkit password prompt: a dimmed scrim over the output with a centred Forma
// card. Shown by the orchestrator only while PolkitAgent.active is true, on an
// exclusive overlay surface, so the keyboard reaches the field.
Item {
    id: root

    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)
    // polkit's prompt is "Password: "; the label is the word alone.
    readonly property string _promptLabel: {
        var p = PolkitAgent.prompt.replace(/[:\s]+$/, "")
        return p !== "" ? p : "Password"
    }

    function submit() {
        if (PolkitAgent.busy || !PolkitAgent.active)
            return
        // Clear the field first so the typed secret does not outlive the submit.
        var response = passwordField.text
        passwordField.text = ""
        PolkitAgent.respond(response)
    }

    function cancel() {
        passwordField.text = ""
        PolkitAgent.cancel()
    }

    function focusField() {
        if (PolkitAgent.active && !PolkitAgent.busy)
            passwordField.focusInput()
    }

    Component.onCompleted: {
        card.forceActiveFocus()
        focusField()
    }

    // Each new prompt (and each new request) brings focus back to the field
    // and empties it; a finished request leaves nothing behind.
    Connections {
        target: PolkitAgent
        function onStateChanged() {
            if (!PolkitAgent.active) {
                passwordField.text = ""
                return
            }
            // Deferred: the field is re-enabled by the same change that
            // raised this signal, so its enabled state is current only later.
            Qt.callLater(root.focusField)
        }
    }

    // Scrim: covers the whole output, click-blocking; a click outside the
    // card is a cancel, as in Skew's other overlays.
    Rectangle {
        anchors.fill: parent
        color: Forma.withAlpha(Forma.scrim, 0.45 * entranceSpring.value)

        MouseArea {
            anchors.fill: parent
            onClicked: root.cancel()
        }
    }

    FormaSpring {
        id: entranceSpring
        target: 1.0
        preset: "snappy"
    }

    FormaSurface {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - Forma.space6, Forma.space8 * 16)
        height: cardContent.implicitHeight + Forma.space5 * 2
        level: 4
        cornerToken: "xl"
        innerPadding: 0
        opacity: entranceSpring.value
        scale: 0.94 + 0.06 * entranceSpring.value
        focus: true

        Keys.onEscapePressed: function(event) {
            root.cancel()
            event.accepted = true
        }

        // Clicks inside the card must not reach the scrim.
        MouseArea {
            anchors.fill: parent
            onClicked: function(mouse) { mouse.accepted = true }
        }

        ColumnLayout {
            id: cardContent
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Forma.space5
            spacing: Forma.space4

            RowLayout {
                Layout.fillWidth: true
                spacing: Forma.space3

                Image {
                    Layout.preferredWidth: Forma.space6
                    Layout.preferredHeight: Forma.space6
                    source: "image://skew/bird/" + root._birdHex
                    sourceSize: Qt.size(width, height)
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                }

                Text {
                    Layout.fillWidth: true
                    text: "Authentication required"
                    elide: Text.ElideRight
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.titleLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }
            }

            Text {
                Layout.fillWidth: true
                visible: PolkitAgent.message !== ""
                text: PolkitAgent.message
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyLarge
                color: Forma.onSurface
            }

            Text {
                Layout.fillWidth: true
                text: "Authenticate as " + PolkitAgent.identityName
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.labelLarge
                color: Forma.onSurfaceVariant
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: Forma.space1

                Text {
                    text: root._promptLabel
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.onSurfaceVariant
                }

                FormaTextField {
                    id: passwordField
                    Layout.fillWidth: true
                    echoMode: PolkitAgent.echo ? TextInput.Normal : TextInput.Password
                    enabled: !PolkitAgent.busy
                    onAccepted: root.submit()
                    onEscapePressed: root.cancel()
                }
            }

            Text {
                Layout.fillWidth: true
                visible: PolkitAgent.error !== ""
                text: PolkitAgent.error
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: Forma.error
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
            }

            Text {
                Layout.fillWidth: true
                visible: PolkitAgent.info !== ""
                text: PolkitAgent.info
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: Forma.onSurfaceVariant
            }

            // Transparency: the action polkit is authorising.
            Text {
                Layout.fillWidth: true
                visible: PolkitAgent.actionId !== ""
                text: PolkitAgent.actionId
                elide: Text.ElideMiddle
                font.family: Forma.monoFontFamily
                font.pixelSize: Forma.labelSmall
                color: Forma.onSurfaceVariant
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: Forma.space2
                spacing: Forma.space2

                Item { Layout.fillWidth: true }

                FormaButton {
                    variant: "text"
                    text: "Cancel"
                    enabled: !PolkitAgent.busy
                    onClicked: root.cancel()
                }

                FormaButton {
                    variant: "filled"
                    text: "Authenticate"
                    enabled: !PolkitAgent.busy
                    onClicked: root.submit()
                }
            }
        }
    }
}
