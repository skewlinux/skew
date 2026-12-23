import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property string text: ""
    property bool selected: false
    property string forceState: ""

    signal clicked()

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && mouseArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && (mouseArea.pressed || _keyPressed))
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)
    readonly property bool isSelected: (forceState === "selected") ? true : selected

    property bool _keyPressed: false

    readonly property color _fgColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
        return isSelected ? Forma.onSecondaryContainer : Forma.onSurfaceVariant
    }

    implicitWidth: Math.max(Forma.space8 * 2, contentRow.implicitWidth + Forma.space3 * 2)
    implicitHeight: Forma.compact ? Forma.space7 : Forma.space8

    activeFocusOnTab: !isForced && effectiveEnabled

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
            root.clicked()
            event.accepted = true
        }
    }

    Rectangle {
        id: focusRing
        visible: root.isFocused
        anchors.fill: chipRect
        anchors.margins: -Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: chipRect.radius > 0 ? chipRect.radius + Forma.space1 : 0
    }

    Rectangle {
        id: chipRect
        anchors.fill: parent
        radius: Forma.radius("sm", width, height)
        color: {
            if (root.isDisabled)
                return root.isSelected ? Forma.withAlpha(Forma.onSurface, 0.12) : "transparent"
            return root.isSelected ? Forma.secondaryContainer : Forma.surfaceContainerLow
        }
        border.width: 1
        border.color: {
            if (root.isDisabled)
                return Forma.withAlpha(Forma.onSurface, 0.12)
            return root.isSelected ? Forma.withAlpha(Forma.secondary, 0.35) : Forma.outlineVariant
        }

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: {
                if (root.isDisabled) return "transparent"
                if (root.isPressed) return Forma.withAlpha(root._fgColor, 0.16)
                if (root.isHovered) return Forma.withAlpha(root._fgColor, 0.08)
                if (root.isFocused) return Forma.withAlpha(root._fgColor, 0.12)
                return "transparent"
            }
        }
    }

    RowLayout {
        id: contentRow
        anchors.centerIn: parent
        spacing: Forma.space1

        Text {
            visible: root.isSelected
            text: "\u2713"
            font.family: Forma.fontFamily
            font.pixelSize: Forma.labelMedium
            font.weight: Font.Bold
            color: root._fgColor
            verticalAlignment: Text.AlignVCenter
        }

        Text {
            text: root.text
            font.family: Forma.fontFamily
            font.pixelSize: Forma.labelMedium
            font.weight: Font.Medium
            color: root._fgColor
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
            if (!root.isForced && root.effectiveEnabled) {
                root.forceActiveFocus()
                root.clicked()
            }
        }
    }
}
