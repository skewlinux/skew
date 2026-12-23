import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property string variant: "filled" // "filled" | "tonal" | "outlined" | "text" | "icon"
    property string text: ""
    property string iconGlyph: ""
    property string forceState: ""
    property bool selected: false
    property bool compact: Forma.compact

    signal clicked()

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && mouseArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && (mouseArea.pressed || _keyPressed))
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)
    readonly property bool isSelected: isForced ? (forceState === "selected") : selected

    property bool _keyPressed: false

    readonly property real _height: compact ? Forma.space8 : (Forma.space8 + Forma.space2)
    readonly property real _hPad: variant === "icon" ? 0 : (compact ? Forma.space3 : Forma.space4)

    readonly property color _containerColor: {
        if (isDisabled) {
            return (variant === "outlined" || variant === "text")
                   ? "transparent"
                   : Forma.withAlpha(Forma.onSurface, 0.12)
        }
        switch (variant) {
        case "filled":
            return isSelected ? Forma.primaryContainer : Forma.primary
        case "tonal":
            return isSelected ? Forma.primary : Forma.secondaryContainer
        case "outlined":
            return isSelected ? Forma.primaryContainer : "transparent"
        case "text":
            return isSelected ? Forma.withAlpha(Forma.primary, 0.12) : "transparent"
        case "icon":
            return isSelected ? Forma.primaryContainer : "transparent"
        default:
            return Forma.primary
        }
    }

    readonly property color _contentColor: {
        if (isDisabled)
            return Forma.withAlpha(Forma.onSurface, 0.38)
        switch (variant) {
        case "filled":
            return isSelected ? Forma.onPrimaryContainer : Forma.onPrimary
        case "tonal":
            return isSelected ? Forma.onPrimary : Forma.onSecondaryContainer
        case "outlined":
            return isSelected ? Forma.onPrimaryContainer : Forma.primary
        case "text":
            return Forma.primary
        case "icon":
            return isSelected ? Forma.onPrimaryContainer : Forma.onSurface
        default:
            return Forma.onPrimary
        }
    }

    readonly property color _borderColor: {
        if (variant !== "outlined")
            return "transparent"
        if (isDisabled)
            return Forma.withAlpha(Forma.onSurface, 0.12)
        return isSelected ? Forma.primary : Forma.outline
    }

    readonly property real _stateAlpha: {
        if (isDisabled) return 0.0
        if (isPressed) return 0.16
        if (isHovered) return 0.08
        if (isFocused) return 0.12
        return 0.0
    }

    readonly property real _restRadius: Forma.radius("full", width, height)
    readonly property real _pressedRadius: Forma.radius("sm", width, height)

    FormaSpring {
        id: radiusSpring
        target: root.isPressed ? root._pressedRadius : root._restRadius
        preset: "snappy"
    }

    implicitWidth: variant === "icon"
                   ? _height
                   : Math.max(Forma.space8 * 2, contentRow.implicitWidth + _hPad * 2)
    implicitHeight: _height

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
        anchors.fill: bgRect
        anchors.margins: -Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: bgRect.radius > 0 ? bgRect.radius + Forma.space1 : 0
    }

    Rectangle {
        id: bgRect
        anchors.fill: parent
        radius: radiusSpring.value
        color: root._containerColor
        border.width: root.variant === "outlined" ? 1 : 0
        border.color: root._borderColor

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: Forma.withAlpha(root._contentColor, root._stateAlpha)
        }
    }

    RowLayout {
        id: contentRow
        anchors.centerIn: parent
        spacing: (root.iconGlyph !== "" && root.text !== "" && root.variant !== "icon") ? Forma.space2 : 0

        Text {
            visible: root.iconGlyph !== ""
            text: root.iconGlyph
            font.family: Forma.fontFamily
            font.pixelSize: root.variant === "icon" ? Forma.titleMedium : Forma.labelLarge
            color: root._contentColor
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: Text.AlignHCenter
        }

        Text {
            visible: root.text !== "" && root.variant !== "icon"
            text: root.text
            font.family: Forma.fontFamily
            font.pixelSize: root.compact ? Forma.labelMedium : Forma.labelLarge
            font.weight: Font.Medium
            color: root._contentColor
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: Text.AlignHCenter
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
