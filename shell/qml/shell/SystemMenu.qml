import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    property bool _opened: true
    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)

    function prepareOpen() {
        SessionActions.clearStatus()
        _opened = false
        entranceSpring.snap(0.0)
        _opened = true
        card.forceActiveFocus()
    }

    function modeIndexFromName(modeName) {
        var m = (modeName || "").toLowerCase()
        if (m === "modern") return 1
        if (m === "tiling") return 2
        return 0
    }

    function modeNameFromIndex(idx) {
        if (idx === 1) return "modern"
        if (idx === 2) return "tiling"
        return "classic"
    }

    function modeDescription(modeName) {
        var m = (modeName || "").toLowerCase()
        if (m === "modern") return "Top status bar and centered floating dock"
        if (m === "tiling") return "Compact top bar with automatic tiling layout"
        return "Floating bottom taskbar with window strip and workspaces"
    }

    FormaSpring {
        id: entranceSpring
        target: root._opened ? 1.0 : 0.0
        preset: "snappy"
    }

    // Dimming scrim
    Rectangle {
        anchors.fill: parent
        color: Forma.withAlpha(Forma.scrim, 0.45 * entranceSpring.value)

        MouseArea {
            anchors.fill: parent
            onClicked: ShellUI.closeSystemMenu()
        }
    }

    // Centered floating card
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
            ShellUI.closeSystemMenu()
            event.accepted = true
        }

        // Absorb clicks inside the card so they do not hit the scrim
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

            // Header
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

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: "Skew Desktop"
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.titleLarge
                        font.weight: Font.DemiBold
                        color: Forma.onSurface
                    }

                    RowLayout {
                        spacing: Forma.space2

                        FormaChip {
                            text: Forma.themeName
                            selected: false
                            onClicked: SessionActions.openSettings("appearance")
                        }
                    }
                }

                FormaButton {
                    variant: "tonal"
                    text: "Skew Control"
                    compact: true
                    onClicked: SessionActions.openSettings("general")
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: Forma.outlineVariant
            }

            // Desktop Mode section
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Forma.space2

                Text {
                    text: "Desktop Mode"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }

                FormaSegmentedControl {
                    id: modeControl
                    Layout.fillWidth: true
                    model: ["Classic", "Modern", "Tiling"]
                    currentIndex: root.modeIndexFromName(Shell.mode)
                    onActivated: function(idx) {
                        Shell.setMode(root.modeNameFromIndex(idx))
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: root.modeDescription(Shell.mode)
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodySmall
                    color: Forma.onSurfaceVariant
                    wrapMode: Text.WordWrap
                }
            }

            // Skew Play section
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Forma.space2

                Text {
                    text: "Skew Play"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }

                FormaMenuItem {
                    Layout.fillWidth: true
                    text: "Switch to Gaming Mode"
                    subtitle: "SteamOS Gaming Mode \u00B7 gamescope session"
                    trailingText: "Skew Play"
                    leadingGlyph: "\u25B8"
                    accent: true
                    onClicked: SessionActions.switchToGamingMode()
                }
            }

            // Inline status banner
            Rectangle {
                visible: SessionActions.statusMessage !== ""
                Layout.fillWidth: true
                implicitHeight: statusText.implicitHeight + Forma.space3
                radius: Forma.radius("sm", width, height)
                color: Forma.primaryContainer
                border.width: 1
                border.color: Forma.withAlpha(Forma.primary, 0.35)

                Text {
                    id: statusText
                    anchors.fill: parent
                    anchors.margins: Forma.space2
                    text: SessionActions.statusMessage
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodySmall
                    color: Forma.onPrimaryContainer
                    wrapMode: Text.WordWrap
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: Forma.outlineVariant
            }

            // Power & Session row
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Forma.space2

                Text {
                    text: "Power & Session"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Forma.space2

                    FormaButton {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        variant: "outlined"
                        compact: true
                        text: "Lock"
                        onClicked: SessionActions.lockSession()
                    }

                    FormaButton {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        variant: "outlined"
                        compact: true
                        text: "Suspend"
                        onClicked: SessionActions.suspend()
                    }

                    FormaButton {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        variant: "outlined"
                        compact: true
                        text: "Log Out"
                        onClicked: SessionActions.logOut()
                    }

                    FormaButton {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        variant: "tonal"
                        compact: true
                        text: "Reboot"
                        onClicked: SessionActions.reboot()
                    }

                    FormaButton {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        variant: "filled"
                        compact: true
                        text: "Power Off"
                        onClicked: SessionActions.powerOff()
                    }
                }
            }
        }
    }
}
