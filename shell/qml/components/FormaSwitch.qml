import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property bool checked: false
    property string forceState: ""
    property string text: ""

    signal toggled(bool checked)

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && mouseArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && (mouseArea.pressed || _keyPressed))
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)
    readonly property bool isChecked: (forceState === "selected") ? true : checked

    property bool _keyPressed: false

    readonly property real _trackWidth: Forma.space8 + Forma.space5
    readonly property real _trackHeight: Forma.space8
    readonly property real _targetThumbSize: {
        if (isPressed) return Forma.space7
        if (isChecked) return Forma.space6
        if (isHovered) return Forma.space5
        return Forma.space4
    }

    FormaSpring {
        id: posSpring
        target: root.isChecked ? 1.0 : 0.0
        preset: "expressive"
    }

    FormaSpring {
        id: sizeSpring
        target: root._targetThumbSize
        preset: "snappy"
    }

    implicitWidth: rowLayout.implicitWidth
    implicitHeight: Math.max(_trackHeight, rowLayout.implicitHeight)

    activeFocusOnTab: !isForced && effectiveEnabled

    function _toggle() {
        if (isForced || !effectiveEnabled) return
        root.checked = !root.checked
        root.toggled(root.checked)
    }

    Keys.onPressed: function(event) {
        if (!effectiveEnabled || isForced) return
        if (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            _keyPressed = true
            event.accepted = true
        }
    }

    Keys.onReleased: function(event) {
        if (!effectiveEnabled || isForced) return
        if (_keyPressed && (event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
            _keyPressed = false
            _toggle()
            event.accepted = true
        }
    }

    RowLayout {
        id: rowLayout
        anchors.verticalCenter: parent.verticalCenter
        spacing: root.text !== "" ? Forma.space3 : 0

        Item {
            id: trackWrap
            Layout.preferredWidth: root._trackWidth
            Layout.preferredHeight: root._trackHeight

            Rectangle {
                id: focusRing
                visible: root.isFocused
                anchors.fill: track
                anchors.margins: -Forma.space1
                color: "transparent"
                border.width: 2
                border.color: Forma.primary
                radius: track.radius > 0 ? track.radius + Forma.space1 : 0
            }

            Rectangle {
                id: track
                anchors.fill: parent
                radius: Forma.radius("full", width, height)
                color: {
                    if (root.isDisabled) {
                        return root.isChecked
                               ? Forma.withAlpha(Forma.onSurface, 0.12)
                               : Forma.withAlpha(Forma.surfaceContainerHighest, 0.12)
                    }
                    return root.isChecked ? Forma.primary : Forma.surfaceContainerHighest
                }
                border.width: root.isChecked ? 0 : 2
                border.color: root.isDisabled
                              ? Forma.withAlpha(Forma.onSurface, 0.38)
                              : Forma.outline
            }

            Rectangle {
                id: halo
                width: root._trackHeight + Forma.space2
                height: root._trackHeight + Forma.space2
                radius: Forma.radius("full", width, height)
                anchors.verticalCenter: thumb.verticalCenter
                anchors.horizontalCenter: thumb.horizontalCenter
                color: {
                    if (root.isDisabled) return "transparent"
                    var baseColor = root.isChecked ? Forma.primary : Forma.onSurface
                    if (root.isPressed) return Forma.withAlpha(baseColor, 0.16)
                    if (root.isHovered) return Forma.withAlpha(baseColor, 0.08)
                    if (root.isFocused) return Forma.withAlpha(baseColor, 0.12)
                    return "transparent"
                }
            }

            Rectangle {
                id: thumb
                width: sizeSpring.value
                height: sizeSpring.value
                radius: Forma.radius("full", width, height)
                y: (track.height - height) / 2
                x: (track.height / 2) + posSpring.value * (track.width - track.height) - width / 2
                color: {
                    if (root.isDisabled)
                        return root.isChecked ? Forma.surface : Forma.withAlpha(Forma.onSurface, 0.38)
                    if (root.isChecked)
                        return Forma.onPrimary
                    return (root.isHovered || root.isPressed) ? Forma.onSurfaceVariant : Forma.outline
                }
            }
        }

        Text {
            visible: root.text !== ""
            text: root.text
            font.family: Forma.fontFamily
            font.pixelSize: Forma.bodyMedium
            color: root.isDisabled ? Forma.withAlpha(Forma.onSurface, 0.38) : Forma.onSurface
            verticalAlignment: Text.AlignVCenter
        }
    }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        enabled: !root.isForced && root.effectiveEnabled
        hoverEnabled: true
        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: {
            root.forceActiveFocus()
            root._toggle()
        }
    }
}
