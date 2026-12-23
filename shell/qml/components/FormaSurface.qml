import QtQuick
import Skew.Forma 1.0

Item {
    id: root

    property int level: 1
    property string cornerToken: "md"

    readonly property color _levelFillColor: {
        switch (level) {
        case 0: return Forma.surface
        case 1: return Forma.surfaceContainerLow
        case 2: return Forma.surfaceContainer
        case 3: return Forma.surfaceContainerHigh
        case 4: return Forma.surfaceContainerHighest
        default: return Forma.surfaceContainerHighest
        }
    }

    property color fillColor: _levelFillColor
    property color borderColor: Forma.outlineVariant
    property int borderWidth: level > 0 ? 1 : 0
    property real innerPadding: 0

    readonly property real surfaceRadius: Forma.radius(cornerToken, width, height)
    readonly property real contentRadius: Forma.nestedRadius(surfaceRadius, innerPadding)

    default property alias content: innerItem.data

    readonly property real _blur: Forma.shadowBlur(level)
    readonly property real _offsetY: Forma.shadowOffsetY(level)
    readonly property real _opacity: Forma.shadowOpacity(level)

    implicitWidth: (innerItem.children.length > 0
                    ? (innerItem.children[0].implicitWidth > 0
                       ? innerItem.children[0].implicitWidth
                       : innerItem.childrenRect.width)
                    : 0) + innerPadding * 2
    implicitHeight: (innerItem.children.length > 0
                     ? (innerItem.children[0].implicitHeight > 0
                        ? innerItem.children[0].implicitHeight
                        : innerItem.childrenRect.height)
                     : 0) + innerPadding * 2

    Rectangle {
        id: ambientShadow
        visible: root.level > 0 && root._opacity > 0
        x: -root._blur * 0.5
        y: root._offsetY * 0.25 - root._blur * 0.35
        width: root.width + root._blur
        height: root.height + root._blur
        radius: root.surfaceRadius > 0 ? root.surfaceRadius + root._blur * 0.5 : 0
        color: Forma.withAlpha(Forma.shadow, root._opacity * 0.35)
    }

    Rectangle {
        id: keyShadow
        visible: root.level > 0 && root._opacity > 0
        x: -root._blur * 0.2
        y: root._offsetY - root._blur * 0.15
        width: root.width + root._blur * 0.4
        height: root.height + root._blur * 0.4
        radius: root.surfaceRadius > 0 ? root.surfaceRadius + root._blur * 0.2 : 0
        color: Forma.withAlpha(Forma.shadow, root._opacity * 0.65)
    }

    Rectangle {
        id: surfaceRect
        anchors.fill: parent
        radius: root.surfaceRadius
        color: root.fillColor
        border.color: root.borderColor
        border.width: root.borderWidth
    }

    Item {
        id: innerItem
        anchors.fill: parent
        anchors.margins: root.innerPadding
    }
}
