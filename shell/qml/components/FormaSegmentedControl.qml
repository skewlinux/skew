import QtQuick
import Skew.Forma 1.0

Item {
    id: root

    property var model: []
    property int currentIndex: 0
    property string forceState: ""

    signal activated(int index)

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : false
    readonly property bool isPressed: isForced ? (forceState === "pressed") : false
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)

    readonly property int _count: model ? model.length : 0
    readonly property int _effectiveIndex: {
        if (_count <= 0) return -1
        if (forceState === "selected" && currentIndex < 0) return 0
        return Math.max(0, Math.min(_count - 1, currentIndex))
    }

    readonly property real _pad: Forma.space1
    readonly property real _segHPad: Forma.compact ? Forma.space3 : Forma.space4
    readonly property real _height: Forma.compact ? Forma.space8 : (Forma.space8 + Forma.space1)

    FontMetrics {
        id: fm
        font.family: Forma.fontFamily
        font.pixelSize: Forma.compact ? Forma.labelMedium : Forma.labelLarge
        font.weight: Font.Medium
    }

    readonly property real _minSegWidth: {
        var maxW = Forma.space8
        if (root.model) {
            for (var i = 0; i < root.model.length; ++i) {
                var w = fm.advanceWidth(String(root.model[i]))
                if (w > maxW) maxW = w
            }
        }
        return maxW + _segHPad * 2
    }

    readonly property real _segWidth: _count > 0 ? Math.max(_minSegWidth, (width - _pad * 2) / _count) : 0
    readonly property real _outerRadius: Forma.radius("full", width, height)
    readonly property real _innerRadius: Forma.nestedRadius(_outerRadius, _pad)

    FormaSpring {
        id: pillSpring
        target: root._effectiveIndex >= 0 ? root._effectiveIndex : 0
        preset: "snappy"
    }

    implicitWidth: _count > 0 ? (_minSegWidth * _count + _pad * 2) : (Forma.space8 * 3)
    implicitHeight: _height

    activeFocusOnTab: !isForced && effectiveEnabled

    Keys.onLeftPressed: function(event) {
        if (isForced || !effectiveEnabled || _count <= 0) return
        var next = (_effectiveIndex - 1 + _count) % _count
        if (next !== currentIndex) {
            currentIndex = next
            activated(next)
        }
        event.accepted = true
    }

    Keys.onRightPressed: function(event) {
        if (isForced || !effectiveEnabled || _count <= 0) return
        var next = (_effectiveIndex + 1) % _count
        if (next !== currentIndex) {
            currentIndex = next
            activated(next)
        }
        event.accepted = true
    }

    Rectangle {
        id: focusRing
        visible: root.isFocused
        anchors.fill: container
        anchors.margins: -Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: container.radius > 0 ? container.radius + Forma.space1 : 0
    }

    Rectangle {
        id: container
        anchors.fill: parent
        radius: root._outerRadius
        color: root.isDisabled
               ? Forma.withAlpha(Forma.surfaceContainerHigh, 0.5)
               : Forma.surfaceContainerHigh
        border.width: 1
        border.color: root.isDisabled
                      ? Forma.withAlpha(Forma.onSurface, 0.12)
                      : Forma.outlineVariant

        Rectangle {
            id: activePill
            visible: root._count > 0 && root._effectiveIndex >= 0
            x: root._pad + pillSpring.value * root._segWidth
            y: root._pad
            width: root._segWidth
            height: Math.max(0, container.height - root._pad * 2)
            radius: root._innerRadius
            color: root.isDisabled
                   ? Forma.withAlpha(Forma.onSurface, 0.12)
                   : Forma.primaryContainer
            border.width: root.isPressed ? 1 : 0
            border.color: Forma.primary

            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: {
                    if (root.isDisabled) return "transparent"
                    if (root.isPressed) return Forma.withAlpha(Forma.onPrimaryContainer, 0.14)
                    if (root.forceState === "selected") return Forma.withAlpha(Forma.primary, 0.08)
                    return "transparent"
                }
            }
        }

        Row {
            anchors.fill: parent
            anchors.margins: root._pad

            Repeater {
                model: root.model

                Item {
                    id: segItem
                    width: root._segWidth
                    height: Math.max(0, container.height - root._pad * 2)

                    readonly property bool isCurrent: index === root._effectiveIndex
                    readonly property bool segHovered: root.isForced
                                                       ? (root.isHovered && index === (root._count > 1 ? 1 : 0))
                                                       : (root.effectiveEnabled && segMouse.containsMouse)
                    readonly property bool segPressed: root.isForced
                                                       ? (root.isPressed && isCurrent)
                                                       : (root.effectiveEnabled && segMouse.pressed)

                    Rectangle {
                        anchors.fill: parent
                        radius: root._innerRadius
                        color: {
                            if (root.isDisabled) return "transparent"
                            var fg = segItem.isCurrent ? Forma.onPrimaryContainer : Forma.onSurfaceVariant
                            if (segItem.segPressed) return Forma.withAlpha(fg, 0.16)
                            if (segItem.segHovered) return Forma.withAlpha(fg, 0.08)
                            return "transparent"
                        }
                    }

                    Text {
                        anchors.centerIn: parent
                        width: Math.max(0, parent.width - Forma.space2)
                        text: String(modelData)
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.compact ? Forma.labelMedium : Forma.labelLarge
                        font.weight: segItem.isCurrent ? Font.DemiBold : Font.Medium
                        color: {
                            if (root.isDisabled)
                                return Forma.withAlpha(Forma.onSurface, 0.38)
                            return segItem.isCurrent ? Forma.onPrimaryContainer : Forma.onSurfaceVariant
                        }
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: segMouse
                        anchors.fill: parent
                        enabled: !root.isForced && root.effectiveEnabled
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            if (!root.isForced && root.effectiveEnabled) {
                                root.forceActiveFocus()
                                root.currentIndex = index
                                root.activated(index)
                            }
                        }
                    }
                }
            }
        }
    }
}
