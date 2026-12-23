import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    property date now: new Date()
    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)
    readonly property string _focusedLabel: Shell.focusedAppId !== "" ? Shell.focusedAppId : Shell.focusedTitle

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: root.now = new Date()
    }

    FormaSurface {
        id: barSurface
        anchors.fill: parent
        anchors.leftMargin: Forma.space2
        anchors.rightMargin: Forma.space2
        anchors.topMargin: Forma.space1
        anchors.bottomMargin: Forma.space1
        level: 1
        cornerToken: "lg"
        innerPadding: 0

        Item {
            anchors.fill: parent
            anchors.leftMargin: Forma.space2
            anchors.rightMargin: Forma.space2

            // Left: Skew bird mark + workspace pills/dots 1..10
            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: Forma.space2

                Item {
                    width: Forma.space5
                    height: Forma.space5
                    anchors.verticalCenter: parent.verticalCenter

                    Image {
                        anchors.centerIn: parent
                        width: Forma.space4 + 2
                        height: Forma.space4 + 2
                        source: "image://skew/bird/" + root._birdHex
                        sourceSize: Qt.size(width, height)
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellUI.openSearch()
                    }
                }

                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Forma.space1

                    Repeater {
                        model: 10

                        Item {
                            id: wsItem
                            readonly property int wsIndex: index + 1
                            readonly property bool isActive: Shell.activeWorkspace === wsIndex
                            readonly property bool isOccupied: (Shell.occupiedMask & (1 << (wsIndex - 1))) !== 0
                            // Only the active workspace and those with windows take space in the bar.
                            visible: isActive || isOccupied

                            FormaSpring {
                                id: pillWidthSpring
                                target: wsItem.isActive ? (Forma.space6) : (wsItem.isOccupied ? Forma.space4 : Forma.space3)
                                preset: "snappy"
                            }

                            width: Math.max(Forma.space3, pillWidthSpring.value)
                            height: Forma.space5

                            Rectangle {
                                anchors.centerIn: parent
                                width: parent.width
                                height: wsItem.isActive ? Forma.space5 : (wsItem.isOccupied ? Forma.space4 : Forma.space2)
                                radius: Forma.radius("full", width, height)
                                color: {
                                    if (wsItem.isActive) return Forma.primary
                                    if (wsItem.isOccupied) return Forma.surfaceContainerHighest
                                    return wsMouse.containsMouse ? Forma.surfaceContainerHigh : Forma.outlineVariant
                                }

                                Text {
                                    visible: wsItem.isActive || wsItem.isOccupied
                                    anchors.centerIn: parent
                                    text: String(wsItem.wsIndex)
                                    font.family: Forma.fontFamily
                                    font.pixelSize: Forma.labelSmall
                                    font.weight: wsItem.isActive ? Font.Bold : Font.Medium
                                    color: wsItem.isActive ? Forma.onPrimary : Forma.onSurfaceVariant
                                }
                            }

                            MouseArea {
                                id: wsMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Shell.activateWorkspace(wsItem.wsIndex)
                            }
                        }
                    }
                }
            }

            // Center: date & clock
            Text {
                anchors.centerIn: parent
                text: Qt.formatDateTime(root.now, "ddd MMM d  HH:mm")
                font.family: Forma.fontFamily
                font.pixelSize: Forma.labelMedium
                font.weight: Font.Medium
                color: Forma.onSurface
            }

            // Right: focused app badge + Search button + System Menu button
            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Forma.space2

                Rectangle {
                    visible: root._focusedLabel !== ""
                    anchors.verticalCenter: parent.verticalCenter
                    height: Forma.space5
                    width: Math.min(Forma.space8 * 5, badgeText.implicitWidth + badgeIcon.width + Forma.space4)
                    radius: Forma.radius("full", width, height)
                    color: Forma.secondaryContainer

                    AppIcon {
                        id: badgeIcon
                        anchors.left: parent.left
                        anchors.leftMargin: Forma.space2
                        anchors.verticalCenter: parent.verticalCenter
                        visible: Shell.focusedAppId !== ""
                        width: visible ? size : 0
                        appId: Shell.focusedAppId
                    }

                    Text {
                        id: badgeText
                        anchors.left: badgeIcon.right
                        anchors.leftMargin: badgeIcon.visible ? Forma.space1 : 0
                        anchors.right: parent.right
                        anchors.rightMargin: Forma.space2
                        anchors.verticalCenter: parent.verticalCenter
                        text: root._focusedLabel
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.labelSmall
                        font.weight: Font.Medium
                        color: Forma.onSecondaryContainer
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                    }
                }

                Item {
                    id: searchBtn
                    width: Forma.space5 + Forma.space1
                    height: Forma.space5
                    anchors.verticalCenter: parent.verticalCenter

                    Rectangle {
                        anchors.fill: parent
                        radius: Forma.radius("full", width, height)
                        color: searchMouse.pressed
                               ? Forma.withAlpha(Forma.primary, 0.20)
                               : (searchMouse.containsMouse ? Forma.surfaceContainerHighest : Forma.surfaceContainerHigh)

                        // Vector magnifying glass glyph
                        Item {
                            anchors.centerIn: parent
                            width: Forma.space3
                            height: Forma.space3

                            Rectangle {
                                x: 1
                                y: 1
                                width: parent.width - 4
                                height: parent.width - 4
                                radius: width * 0.5
                                color: "transparent"
                                border.width: 1.5
                                border.color: searchMouse.containsMouse ? Forma.primary : Forma.onSurface
                            }

                            Rectangle {
                                x: parent.width - 4
                                y: parent.height - 4
                                width: 4
                                height: 1.5
                                radius: 1
                                rotation: 45
                                color: searchMouse.containsMouse ? Forma.primary : Forma.onSurface
                            }
                        }
                    }

                    MouseArea {
                        id: searchMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellUI.openSearch()
                    }
                }

                Item {
                    id: menuBtn
                    width: Forma.space5 + Forma.space1
                    height: Forma.space5
                    anchors.verticalCenter: parent.verticalCenter

                    Rectangle {
                        anchors.fill: parent
                        radius: Forma.radius("full", width, height)
                        color: menuMouse.pressed
                               ? Forma.withAlpha(Forma.primary, 0.20)
                               : (menuMouse.containsMouse ? Forma.surfaceContainerHighest : Forma.surfaceContainerHigh)

                        Column {
                            anchors.centerIn: parent
                            spacing: 2.5
                            Repeater {
                                model: 3
                                Rectangle {
                                    width: Forma.space3 - 2
                                    height: 1.5
                                    radius: 1
                                    color: menuMouse.containsMouse ? Forma.primary : Forma.onSurface
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: menuMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellUI.openSystemMenu()
                    }
                }
            }
        }
    }
}
