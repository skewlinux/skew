import QtQuick
import Skew.Forma 1.0

Item {
    id: root

    property real from: 0.0
    property real to: 1.0
    property real value: 0.5
    property real stepSize: 0.0
    property string forceState: ""

    signal moved(real value)
    // Final value of a gesture (release, or one key step): for consumers whose
    // writes are expensive (theme file) and should not follow every drag frame.
    signal committed(real value)

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && mouseArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && mouseArea.pressed)
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)
    readonly property bool isSelected: isForced && (forceState === "selected")

    readonly property real _norm: (to > from)
                                  ? Math.max(0.0, Math.min(1.0, (value - from) / (to - from)))
                                  : 0.0
    readonly property real _restThumbSize: Forma.space5
    readonly property real _activeThumbSize: Forma.space6
    readonly property real _trackHeight: Forma.space1 * 1.5
    readonly property real _usableWidth: Math.max(0, width - _restThumbSize)
    readonly property real _thumbCenterX: (_restThumbSize / 2) + _norm * _usableWidth

    FormaSpring {
        id: thumbSizeSpring
        target: (root.isPressed || root.isHovered || root.isSelected)
                ? root._activeThumbSize
                : root._restThumbSize
        preset: "snappy"
    }

    implicitWidth: Forma.space8 * 5
    implicitHeight: Forma.space8

    activeFocusOnTab: !isForced && effectiveEnabled

    function _setFromX(xPos) {
        if (_usableWidth <= 0 || to <= from) return
        var ratio = Math.max(0.0, Math.min(1.0, (xPos - _restThumbSize / 2) / _usableWidth))
        var nextVal = from + ratio * (to - from)
        if (stepSize > 0) {
            nextVal = from + Math.round((nextVal - from) / stepSize) * stepSize
            nextVal = Math.max(from, Math.min(to, nextVal))
        }
        if (nextVal !== root.value) {
            root.value = nextVal
            root.moved(root.value)
        }
    }

    function _nudge(dir) {
        if (isForced || !effectiveEnabled || to <= from) return
        var delta = stepSize > 0 ? stepSize : (to - from) * 0.05
        var nextVal = Math.max(from, Math.min(to, value + dir * delta))
        if (nextVal !== root.value) {
            root.value = nextVal
            root.moved(root.value)
            root.committed(root.value)
        }
    }

    Keys.onLeftPressed: function(event) {
        _nudge(-1)
        event.accepted = true
    }

    Keys.onRightPressed: function(event) {
        _nudge(1)
        event.accepted = true
    }

    Rectangle {
        id: inactiveTrack
        x: root._restThumbSize / 2
        y: (root.height - height) / 2
        width: root._usableWidth
        height: root._trackHeight
        radius: Forma.radius("full", width, height)
        color: root.isDisabled
               ? Forma.withAlpha(Forma.onSurface, 0.12)
               : Forma.surfaceContainerHighest
    }

    Rectangle {
        id: activeTrack
        x: inactiveTrack.x
        y: inactiveTrack.y
        width: Math.max(0, root._norm * root._usableWidth)
        height: inactiveTrack.height
        radius: inactiveTrack.radius
        color: root.isDisabled
               ? Forma.withAlpha(Forma.onSurface, 0.38)
               : (root.isSelected ? Forma.tertiary : Forma.primary)
    }

    Rectangle {
        id: halo
        width: Forma.space8
        height: Forma.space8
        radius: Forma.radius("full", width, height)
        x: root._thumbCenterX - width / 2
        y: (root.height - height) / 2
        color: {
            if (root.isDisabled) return "transparent"
            if (root.isPressed) return Forma.withAlpha(Forma.primary, 0.16)
            if (root.isHovered) return Forma.withAlpha(Forma.primary, 0.08)
            if (root.isFocused) return Forma.withAlpha(Forma.primary, 0.12)
            return "transparent"
        }
    }

    Rectangle {
        id: focusRing
        visible: root.isFocused
        width: thumb.width + Forma.space2
        height: thumb.height + Forma.space2
        x: thumb.x - Forma.space1
        y: thumb.y - Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: thumb.radius > 0 ? thumb.radius + Forma.space1 : 0
    }

    Rectangle {
        id: thumb
        width: thumbSizeSpring.value
        height: thumbSizeSpring.value
        radius: Forma.radius("full", width, height)
        x: root._thumbCenterX - width / 2
        y: (root.height - height) / 2
        color: {
            if (root.isDisabled)
                return Forma.withAlpha(Forma.onSurface, 0.38)
            if (root.isSelected)
                return Forma.primaryContainer
            return Forma.primary
        }
        border.width: root.isSelected ? 2 : 0
        border.color: Forma.primary
    }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        enabled: !root.isForced && root.effectiveEnabled
        hoverEnabled: true
        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onPressed: function(mouse) {
            root.forceActiveFocus()
            root._setFromX(mouse.x)
        }
        onPositionChanged: function(mouse) {
            if (pressed)
                root._setFromX(mouse.x)
        }
        onReleased: root.committed(root.value)
    }
}
