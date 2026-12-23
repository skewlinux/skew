import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    property date now: new Date()
    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: root.now = new Date()
    }

    FormaSurface {
        id: panelSurface
        anchors.fill: parent
        anchors.margins: Forma.space2
        level: 2
        cornerToken: "xl"
        innerPadding: 0

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Forma.space2
            anchors.rightMargin: Forma.space2
            anchors.topMargin: Forma.space1
            anchors.bottomMargin: Forma.space1
            spacing: Forma.space2

            // Left: Skew bird search trigger + workspaces 1..10
            Item {
                id: birdBtn
                Layout.preferredWidth: Forma.space7
                Layout.fillHeight: true

                Rectangle {
                    anchors.fill: parent
                    radius: Forma.radius("full", width, height)
                    color: birdMouse.pressed
                           ? Forma.withAlpha(Forma.primary, 0.22)
                           : (birdMouse.containsMouse
                              ? Forma.withAlpha(Forma.primary, 0.12)
                              : Forma.surfaceContainerHigh)
                    border.width: 1
                    border.color: birdMouse.containsMouse ? Forma.primary : Forma.outlineVariant

                    Image {
                        anchors.centerIn: parent
                        width: Forma.space4 + Forma.space1
                        height: Forma.space4 + Forma.space1
                        source: "image://skew/bird/" + root._birdHex
                        sourceSize: Qt.size(width, height)
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }
                }

                MouseArea {
                    id: birdMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellUI.openSearch()
                }
            }

            Row {
                Layout.alignment: Qt.AlignVCenter
                spacing: Forma.space1

                Repeater {
                    model: 10

                    Item {
                        id: wsPill
                        readonly property int wsIndex: index + 1
                        readonly property bool isActive: Shell.activeWorkspace === wsIndex
                        readonly property bool isOccupied: (Shell.occupiedMask & (1 << (wsIndex - 1))) !== 0
                        // Only the active workspace and those with windows take space in the bar.
                        visible: isActive || isOccupied

                        width: Forma.space6
                        height: Math.max(Forma.space5, panelSurface.height - Forma.space2)

                        Rectangle {
                            anchors.fill: parent
                            radius: Forma.radius("full", width, height)
                            color: {
                                if (wsPill.isActive) return Forma.primary
                                if (wsPill.isOccupied) return Forma.surfaceContainerHighest
                                return "transparent"
                            }
                            border.width: (!wsPill.isActive && wsMouse.containsMouse) ? 1 : 0
                            border.color: Forma.outline

                            Rectangle {
                                anchors.fill: parent
                                radius: parent.radius
                                color: {
                                    var fg = wsPill.isActive ? Forma.onPrimary : Forma.onSurface
                                    if (wsMouse.pressed) return Forma.withAlpha(fg, 0.16)
                                    if (wsMouse.containsMouse) return Forma.withAlpha(fg, 0.08)
                                    return "transparent"
                                }
                            }

                            Text {
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: (!wsPill.isActive && wsPill.isOccupied) ? -1 : 0
                                text: String(wsPill.wsIndex)
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelSmall
                                font.weight: wsPill.isActive ? Font.Bold : Font.Medium
                                color: {
                                    if (wsPill.isActive) return Forma.onPrimary
                                    if (wsPill.isOccupied) return Forma.onSurface
                                    return Forma.onSurfaceVariant
                                }
                            }

                            Rectangle {
                                visible: !wsPill.isActive && wsPill.isOccupied
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 2
                                width: Forma.space1
                                height: 2
                                radius: 1
                                color: Forma.primary
                            }
                        }

                        MouseArea {
                            id: wsMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Shell.activateWorkspace(wsPill.wsIndex)
                        }
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: Forma.space4
                Layout.alignment: Qt.AlignVCenter
                color: Forma.outlineVariant
            }

            // Center: running windows strip
            ListView {
                id: windowsStrip
                Layout.fillWidth: true
                Layout.fillHeight: true
                orientation: ListView.Horizontal
                spacing: Forma.space1
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: Shell.windows

                delegate: Item {
                    id: winItem
                    required property int index
                    required property int windowId
                    required property string appId
                    required property string title
                    required property int workspace
                    required property bool focused
                    required property bool floating
                    required property bool minimized

                    readonly property string displayLabel: title !== "" ? title : (appId !== "" ? appId : "Window")

                    height: windowsStrip.height
                    width: Math.min(Forma.space8 * 6, Math.max(Forma.space8 * 3, winText.implicitWidth + winIcon.size + Forma.space7 + Forma.space4))

                    Rectangle {
                        anchors.fill: parent
                        radius: Forma.radius("sm", width, height)
                        color: winItem.focused ? Forma.primaryContainer : Forma.surfaceContainerHigh
                        border.width: 1
                        border.color: winItem.focused ? Forma.primary : Forma.outlineVariant

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: {
                                var fg = winItem.focused ? Forma.onPrimaryContainer : Forma.onSurface
                                if (winMouse.pressed) return Forma.withAlpha(fg, 0.14)
                                if (winMouse.containsMouse) return Forma.withAlpha(fg, 0.08)
                                return "transparent"
                            }
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Forma.space2
                            anchors.rightMargin: Forma.space1
                            spacing: Forma.space1

                            AppIcon {
                                id: winIcon
                                Layout.alignment: Qt.AlignVCenter
                                appId: winItem.appId
                                dimmed: winItem.minimized
                            }

                            Text {
                                id: winText
                                Layout.fillWidth: true
                                text: winItem.displayLabel
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelMedium
                                font.weight: winItem.focused ? Font.DemiBold : Font.Normal
                                color: winItem.focused ? Forma.onPrimaryContainer : Forma.onSurface
                                opacity: winItem.minimized ? 0.38 : 1.0
                                elide: Text.ElideRight
                                verticalAlignment: Text.AlignVCenter
                            }

                            Item {
                                id: closeBtn
                                Layout.preferredWidth: Forma.space4 + Forma.space1
                                Layout.preferredHeight: Forma.space4 + Forma.space1

                                Rectangle {
                                    anchors.fill: parent
                                    radius: Forma.radius("full", width, height)
                                    color: closeMouse.containsMouse
                                           ? Forma.withAlpha(winItem.focused ? Forma.onPrimaryContainer : Forma.onSurface, 0.14)
                                           : "transparent"

                                    Text {
                                        anchors.centerIn: parent
                                        text: "\u00D7"
                                        font.family: Forma.fontFamily
                                        font.pixelSize: Forma.labelMedium
                                        font.weight: Font.Medium
                                        color: winItem.focused ? Forma.onPrimaryContainer : Forma.onSurfaceVariant
                                    }
                                }

                                MouseArea {
                                    id: closeMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: function(mouse) {
                                        mouse.accepted = true
                                        Shell.closeWindow(winItem.windowId)
                                    }
                                }
                            }
                        }

                        MouseArea {
                            id: winMouse
                            anchors.fill: parent
                            anchors.rightMargin: Forma.space5
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Shell.activateWindow(winItem.windowId)
                        }
                    }
                }
            }

            // Right: clock + System Menu button
            Text {
                Layout.alignment: Qt.AlignVCenter
                text: Qt.formatDateTime(root.now, "HH:mm")
                font.family: Forma.monoFontFamily
                font.pixelSize: Forma.labelMedium
                font.weight: Font.Medium
                color: Forma.onSurface
            }

            Item {
                id: sysMenuBtn
                Layout.preferredWidth: Forma.space7
                Layout.fillHeight: true

                Rectangle {
                    anchors.fill: parent
                    radius: Forma.radius("full", width, height)
                    color: sysMouse.pressed
                           ? Forma.withAlpha(Forma.primary, 0.20)
                           : (sysMouse.containsMouse ? Forma.surfaceContainerHighest : Forma.surfaceContainerHigh)
                    border.width: 1
                    border.color: sysMouse.containsMouse ? Forma.primary : Forma.outlineVariant

                    Column {
                        anchors.centerIn: parent
                        spacing: 3
                        Repeater {
                            model: 3
                            Rectangle {
                                width: Forma.space3
                                height: 1.5
                                radius: 1
                                color: sysMouse.containsMouse ? Forma.primary : Forma.onSurface
                            }
                        }
                    }
                }

                FormaTooltip {
                    anchors.right: parent.left
                    anchors.rightMargin: Forma.space2
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Super+Esc"
                    shown: sysMouse.containsMouse
                }

                MouseArea {
                    id: sysMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellUI.openSystemMenu()
                }
            }
        }
    }
}
