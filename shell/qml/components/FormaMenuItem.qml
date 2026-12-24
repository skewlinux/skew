import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property string text: ""
    property string subtitle: ""
    property string leadingGlyph: ""
    // Optional image (an app icon) in place of the glyph; the glyph shows
    // only while the image is missing or still loading.
    property url leadingImage: ""
    property string trailingText: ""
    property bool accent: false
    property bool danger: false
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

    readonly property color _bgColor: {
        if (isDisabled) return "transparent"
        if (danger) return Forma.errorContainer
        if (accent) return Forma.primaryContainer
        if (isSelected) return Forma.secondaryContainer
        return "transparent"
    }

    readonly property color _fgColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
        if (danger) return Forma.onErrorContainer
        if (accent) return Forma.onPrimaryContainer
        if (isSelected) return Forma.onSecondaryContainer
        return Forma.onSurface
    }

    readonly property color _subColor: {
        if (isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
        if (danger || accent || isSelected) return Forma.withAlpha(_fgColor, 0.8)
        return Forma.onSurfaceVariant
    }

    implicitWidth: Math.max(Forma.space8 * 5, rowLayout.implicitWidth + Forma.space3 * 2)
    implicitHeight: subtitle !== ""
                    ? (Forma.compact ? Forma.space8 + Forma.space3 : Forma.space8 + Forma.space4)
                    : (Forma.compact ? Forma.space8 : Forma.space8 + Forma.space1)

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
        radius: Forma.radius("sm", width, height)
        color: root._bgColor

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
        anchors.leftMargin: Forma.space3
        anchors.rightMargin: Forma.space3
        spacing: Forma.space3

        Image {
            id: leadingImg
            visible: status === Image.Ready
            source: root.leadingImage
            Layout.preferredWidth: Forma.space5
            Layout.preferredHeight: Forma.space5
            sourceSize: Qt.size(Forma.space5 * Screen.devicePixelRatio, Forma.space5 * Screen.devicePixelRatio)
            fillMode: Image.PreserveAspectFit
            smooth: true
        }

        Text {
            visible: root.leadingGlyph !== "" && !leadingImg.visible
            text: root.leadingGlyph
            font.family: Forma.fontFamily
            font.pixelSize: Forma.titleSmall
            color: root._fgColor
            verticalAlignment: Text.AlignVCenter
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0

            Text {
                Layout.fillWidth: true
                text: root.text
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                font.weight: (root.accent || root.danger || root.isSelected) ? Font.DemiBold : Font.Normal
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

        Text {
            visible: root.trailingText !== ""
            text: root.trailingText
            font.family: Forma.monoFontFamily
            font.pixelSize: Forma.labelSmall
            color: root._subColor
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
