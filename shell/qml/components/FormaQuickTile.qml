import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property string title: ""
    property string subtitle: ""
    property string iconGlyph: ""
    property bool active: false
    property string forceState: ""

    signal clicked()

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && mouseArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && (mouseArea.pressed || _keyPressed))
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && activeFocus)
    readonly property bool isActive: (forceState === "selected") ? true : active

    property bool _keyPressed: false

    readonly property real _restRadius: Forma.radius("lg", width, height)
    readonly property real _pressedRadius: Forma.radius("sm", width, height)

    FormaSpring {
        id: radiusSpring
        target: root.isPressed ? root._pressedRadius : root._restRadius
        preset: "expressive"
    }

    readonly property color _bgColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.12)
        return isActive ? Forma.primaryContainer : Forma.surfaceContainerHigh
    }

    readonly property color _fgColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
        return isActive ? Forma.onPrimaryContainer : Forma.onSurface
    }

    readonly property color _subColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
        return isActive ? Forma.withAlpha(Forma.onPrimaryContainer, 0.8) : Forma.onSurfaceVariant
    }

    implicitWidth: Math.max(Forma.space8 * 5, rowLayout.implicitWidth + Forma.space3 * 2)
    implicitHeight: Forma.compact ? (Forma.space8 + Forma.space6) : (Forma.space8 * 2)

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
        anchors.fill: tileRect
        anchors.margins: -Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: tileRect.radius > 0 ? tileRect.radius + Forma.space1 : 0
    }

    Rectangle {
        id: tileRect
        anchors.fill: parent
        radius: radiusSpring.value
        color: root._bgColor
        border.width: (!root.isActive && !root.isDisabled) ? 1 : 0
        border.color: Forma.outlineVariant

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
        id: rowLayout
        anchors.fill: parent
        anchors.margins: Forma.space3
        spacing: Forma.space3

        Rectangle {
            visible: root.iconGlyph !== ""
            Layout.preferredWidth: Forma.space8 + Forma.space1
            Layout.preferredHeight: Forma.space8 + Forma.space1
            radius: Forma.nestedRadius(tileRect.radius, Forma.space3)
            color: {
                if (root.isDisabled) return Forma.withAlpha(Forma.onSurface, 0.08)
                return root.isActive ? Forma.primary : Forma.surfaceContainerHighest
            }

            Text {
                anchors.centerIn: parent
                text: root.iconGlyph
                font.family: Forma.fontFamily
                font.pixelSize: Forma.titleSmall
                color: {
                    if (root.isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
                    return root.isActive ? Forma.onPrimary : Forma.onSurfaceVariant
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0

            Text {
                Layout.fillWidth: true
                text: root.title
                font.family: Forma.fontFamily
                font.pixelSize: Forma.labelLarge
                font.weight: Font.DemiBold
                color: root._fgColor
                elide: Text.ElideRight
            }

            Text {
                Layout.fillWidth: true
                visible: root.subtitle !== ""
                text: root.subtitle
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodySmall
                color: root._subColor
                elide: Text.ElideRight
            }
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
