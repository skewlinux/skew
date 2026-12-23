import QtQuick
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)
    property string hoveredTooltipText: ""
    property real hoveredTooltipX: 0

    FormaSurface {
        id: dockSurface
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Forma.space1
        width: Math.min(parent.width - Forma.space2, dockRow.implicitWidth + Forma.space3 * 2)
        height: Forma.space8 + Forma.space2
        level: 3
        cornerToken: "xl"
        innerPadding: 0

        Row {
            id: dockRow
            anchors.centerIn: parent
            spacing: Forma.space2

            // Skew bird launcher button
            Item {
                id: launcherItem
                width: Forma.space8
                height: Forma.space8

                readonly property bool isHovered: launcherMouse.containsMouse

                FormaSpring {
                    id: launcherScale
                    target: launcherItem.isHovered ? 1.14 : 1.0
                    preset: "expressive"
                }

                Rectangle {
                    id: launcherTile
                    anchors.centerIn: parent
                    anchors.verticalCenterOffset: (launcherScale.value - 1.0) * -Forma.space5
                    width: Forma.space8 - 2
                    height: Forma.space8 - 2
                    scale: launcherScale.value
                    radius: Forma.radius("md", width, height)
                    color: launcherMouse.pressed
                           ? Forma.primaryContainer
                           : (launcherItem.isHovered ? Forma.surfaceContainerHighest : Forma.surfaceContainerHigh)
                    border.width: 1
                    border.color: launcherItem.isHovered ? Forma.primary : Forma.outlineVariant

                    Image {
                        anchors.centerIn: parent
                        width: Forma.space5
                        height: Forma.space5
                        source: "image://skew/bird/" + root._birdHex
                        sourceSize: Qt.size(width, height)
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }
                }

                MouseArea {
                    id: launcherMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: {
                        root.hoveredTooltipText = "Search"
                        var mapped = launcherItem.mapToItem(root, launcherItem.width * 0.5, 0)
                        root.hoveredTooltipX = mapped.x
                    }
                    onExited: {
                        if (root.hoveredTooltipText === "Search")
                            root.hoveredTooltipText = ""
                    }
                    onClicked: ShellUI.openSearch()
                }
            }

            Rectangle {
                width: 1
                height: Forma.space5
                anchors.verticalCenter: parent.verticalCenter
                color: Forma.outlineVariant
            }

            Repeater {
                model: DockAppsModel

                Item {
                    id: appTileItem
                    required property int index
                    required property string appId
                    required property string name
                    required property string glyph
                    required property string exec
                    required property bool running
                    required property bool focused
                    required property int windowCount
                    required property int firstWindowId
                    required property bool isSettings

                    width: Forma.space8
                    height: Forma.space8

                    readonly property bool isHovered: appMouse.containsMouse

                    FormaSpring {
                        id: appScaleSpring
                        target: appTileItem.isHovered ? 1.14 : 1.0
                        preset: "expressive"
                    }

                    Rectangle {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: (appScaleSpring.value - 1.0) * -Forma.space5
                        width: Forma.space8 - 2
                        height: Forma.space8 - 2
                        scale: appScaleSpring.value
                        radius: Forma.radius("md", width, height)
                        color: {
                            if (appTileItem.focused) return Forma.primaryContainer
                            if (appTileItem.running) return Forma.surfaceContainerHighest
                            return Forma.surfaceContainerHigh
                        }
                        border.width: 1
                        border.color: {
                            if (appTileItem.focused) return Forma.primary
                            if (appTileItem.isHovered) return Forma.outline
                            return Forma.outlineVariant
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: {
                                var fg = appTileItem.focused ? Forma.onPrimaryContainer : Forma.onSurface
                                if (appMouse.pressed) return Forma.withAlpha(fg, 0.16)
                                if (appTileItem.isHovered) return Forma.withAlpha(fg, 0.08)
                                return "transparent"
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            anchors.verticalCenterOffset: appTileItem.running ? -1 : 0
                            text: appTileItem.glyph
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.titleSmall
                            font.weight: Font.DemiBold
                            color: appTileItem.focused ? Forma.onPrimaryContainer : Forma.onSurface
                        }

                        Rectangle {
                            visible: appTileItem.running
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 2
                            width: appTileItem.focused ? Forma.space3 : Forma.space1
                            height: 3
                            radius: 1.5
                            color: appTileItem.focused ? Forma.primary : Forma.outline
                        }
                    }

                    MouseArea {
                        id: appMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: {
                            root.hoveredTooltipText = appTileItem.name
                            var mapped = appTileItem.mapToItem(root, appTileItem.width * 0.5, 0)
                            root.hoveredTooltipX = mapped.x
                        }
                        onExited: {
                            if (root.hoveredTooltipText === appTileItem.name)
                                root.hoveredTooltipText = ""
                        }
                        onClicked: DockAppsModel.trigger(appTileItem.index)
                    }
                }
            }
        }
    }

    FormaTooltip {
        id: dockTooltip
        z: 10
        text: root.hoveredTooltipText
        shown: root.hoveredTooltipText !== ""
        x: Math.max(Forma.space1, Math.min(root.width - width - Forma.space1, root.hoveredTooltipX - width * 0.5))
        y: 0
    }
}
