import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    property date now: new Date()
    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)
    readonly property bool _isTiling: Shell.activeLayout === "tiling"
    readonly property string _centerTitle: {
        if (Shell.focusedTitle !== "") return Shell.focusedTitle
        if (Shell.focusedAppId !== "") return Shell.focusedAppId
        return "Workspace " + Shell.activeWorkspace
    }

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

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Forma.space2
            anchors.rightMargin: Forma.space2
            spacing: Forma.space2

            // Left: Skew bird + compact workspace pills 1..10
            Item {
                Layout.preferredWidth: Forma.space5
                Layout.preferredHeight: Forma.space5

                Image {
                    anchors.centerIn: parent
                    width: Forma.space4
                    height: Forma.space4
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
                Layout.alignment: Qt.AlignVCenter
                spacing: 2

                Repeater {
                    model: 10

                    Item {
                        id: wsItem
                        readonly property int wsIndex: index + 1
                        readonly property bool isActive: Shell.activeWorkspace === wsIndex
                        readonly property bool isOccupied: (Shell.occupiedMask & (1 << (wsIndex - 1))) !== 0
                        // Only the active workspace and those with windows take space in the bar.
                        visible: isActive || isOccupied

                        width: Forma.space5
                        height: Forma.space5

                        Rectangle {
                            anchors.fill: parent
                            radius: Forma.radius("xs", width, height)
                            color: {
                                if (wsItem.isActive) return Forma.primary
                                if (wsItem.isOccupied) return Forma.surfaceContainerHighest
                                return wsMouse.containsMouse ? Forma.surfaceContainerHigh : "transparent"
                            }

                            Text {
                                anchors.centerIn: parent
                                text: String(wsItem.wsIndex)
                                font.family: Forma.monoFontFamily
                                font.pixelSize: Forma.labelSmall
                                font.weight: wsItem.isActive ? Font.Bold : Font.Normal
                                color: {
                                    if (wsItem.isActive) return Forma.onPrimary
                                    if (wsItem.isOccupied) return Forma.onSurface
                                    return Forma.onSurfaceVariant
                                }
                            }

                            Rectangle {
                                visible: !wsItem.isActive && wsItem.isOccupied
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 1
                                width: Forma.space1
                                height: 1.5
                                color: Forma.primary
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

            // Center: focused app's icon and window title in monospace
            Item {
                id: center
                Layout.fillWidth: true
                Layout.fillHeight: true

                Row {
                    anchors.centerIn: parent
                    spacing: Forma.space1

                    AppIcon {
                        id: centerIcon
                        anchors.verticalCenter: parent.verticalCenter
                        visible: Shell.focusedAppId !== ""
                        appId: Shell.focusedAppId
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, center.width - (centerIcon.visible ? centerIcon.width + Forma.space1 : 0))
                        text: root._centerTitle
                        font.family: Forma.monoFontFamily
                        font.pixelSize: Forma.labelMedium
                        color: Forma.onSurface
                        elide: Text.ElideRight
                    }
                }
            }

            // Right: layout toggle pill + clock + System Menu trigger
            Item {
                id: layoutPill
                Layout.preferredWidth: layoutText.implicitWidth + Forma.space3
                Layout.preferredHeight: Forma.space5

                Rectangle {
                    anchors.fill: parent
                    radius: Forma.radius("xs", width, height)
                    color: root._isTiling ? Forma.primaryContainer : Forma.surfaceContainerHigh
                    border.width: 1
                    border.color: root._isTiling ? Forma.primary : Forma.outlineVariant

                    Text {
                        id: layoutText
                        anchors.centerIn: parent
                        text: root._isTiling ? "TILE" : "FLOAT"
                        font.family: Forma.monoFontFamily
                        font.pixelSize: Forma.labelSmall
                        font.weight: Font.DemiBold
                        color: root._isTiling ? Forma.onPrimaryContainer : Forma.onSurfaceVariant
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Shell.setLayout("toggle")
                }
            }

            Text {
                Layout.alignment: Qt.AlignVCenter
                text: Qt.formatDateTime(root.now, "HH:mm")
                font.family: Forma.monoFontFamily
                font.pixelSize: Forma.labelMedium
                color: Forma.onSurface
            }

            Item {
                id: sysMenuBtn
                Layout.preferredWidth: Forma.space5
                Layout.preferredHeight: Forma.space5

                Rectangle {
                    anchors.fill: parent
                    radius: Forma.radius("xs", width, height)
                    color: sysMouse.pressed
                           ? Forma.withAlpha(Forma.primary, 0.20)
                           : (sysMouse.containsMouse ? Forma.surfaceContainerHighest : Forma.surfaceContainerHigh)

                    Column {
                        anchors.centerIn: parent
                        spacing: 2
                        Repeater {
                            model: 3
                            Rectangle {
                                width: Forma.space3 - 2
                                height: 1.5
                                color: sysMouse.containsMouse ? Forma.primary : Forma.onSurface
                            }
                        }
                    }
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
