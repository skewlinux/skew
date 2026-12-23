import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0

Item {
    id: root

    property string text: ""
    property string placeholderText: ""
    property string forceState: ""
    property string leadingGlyph: ""
    // TextInput.Normal, or TextInput.Password for secrets (no echo).
    property int echoMode: TextInput.Normal

    readonly property alias inputItem: textInput

    signal accepted()
    signal escapePressed()

    function focusInput() {
        if (!isForced && effectiveEnabled)
            textInput.forceActiveFocus()
    }

    readonly property bool isForced: forceState !== ""
    readonly property bool effectiveEnabled: isForced ? (forceState !== "disabled") : enabled
    readonly property bool isDisabled: !effectiveEnabled
    readonly property bool isHovered: isForced ? (forceState === "hover") : (effectiveEnabled && hoverArea.containsMouse)
    readonly property bool isPressed: isForced ? (forceState === "pressed") : (effectiveEnabled && hoverArea.pressed)
    readonly property bool isFocused: isForced ? (forceState === "focus") : (effectiveEnabled && (activeFocus || textInput.activeFocus))
    readonly property bool isSelected: isForced && (forceState === "selected")

    onTextChanged: {
        if (textInput.text !== text)
            textInput.text = text
    }

    implicitWidth: Forma.space8 * 6
    implicitHeight: Forma.compact ? (Forma.space8 + Forma.space1) : (Forma.space8 + Forma.space3)

    Rectangle {
        id: focusRing
        visible: root.isFocused
        anchors.fill: fieldBox
        anchors.margins: -Forma.space1
        color: "transparent"
        border.width: 2
        border.color: Forma.primary
        radius: fieldBox.radius > 0 ? fieldBox.radius + Forma.space1 : 0
    }

    Rectangle {
        id: fieldBox
        anchors.fill: parent
        radius: Forma.radius("sm", width, height)
        color: {
            if (root.isDisabled)
                return Forma.withAlpha(Forma.onSurface, 0.06)
            if (root.isSelected)
                return Forma.withAlpha(Forma.primaryContainer, 0.4)
            if (root.isFocused || root.isHovered)
                return Forma.surfaceContainerHigh
            return Forma.surfaceContainer
        }
        border.width: root.isFocused ? 2 : 1
        border.color: {
            if (root.isDisabled)
                return Forma.withAlpha(Forma.onSurface, 0.12)
            if (root.isFocused)
                return Forma.primary
            if (root.isHovered || root.isSelected)
                return Forma.outline
            return Forma.outlineVariant
        }

        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: {
                if (root.isDisabled) return "transparent"
                if (root.isPressed) return Forma.withAlpha(Forma.onSurface, 0.10)
                if (root.isHovered) return Forma.withAlpha(Forma.onSurface, 0.04)
                return "transparent"
            }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Forma.space3
            anchors.rightMargin: Forma.space3
            spacing: Forma.space2

            Text {
                visible: root.leadingGlyph !== ""
                text: root.leadingGlyph
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: {
                    if (root.isDisabled) return Forma.withAlpha(Forma.onSurface, 0.38)
                    if (root.isFocused) return Forma.primary
                    return Forma.onSurfaceVariant
                }
                verticalAlignment: Text.AlignVCenter
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Text {
                    anchors.fill: parent
                    visible: textInput.text.length === 0 && root.placeholderText !== ""
                    text: root.placeholderText
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyMedium
                    color: root.isDisabled
                           ? Forma.withAlpha(Forma.onSurface, 0.38)
                           : Forma.onSurfaceVariant
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }

                TextInput {
                    id: textInput
                    anchors.fill: parent
                    verticalAlignment: TextInput.AlignVCenter
                    enabled: !root.isDisabled && !root.isForced
                    clip: true
                    echoMode: root.echoMode
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyMedium
                    color: root.isDisabled
                           ? Forma.withAlpha(Forma.onSurface, 0.38)
                           : Forma.onSurface
                    selectionColor: Forma.primaryContainer
                    selectedTextColor: Forma.onPrimaryContainer
                    cursorVisible: root.isFocused && !root.isDisabled

                    Component.onCompleted: {
                        text = root.text
                    }

                    onTextChanged: {
                        if (root.text !== text)
                            root.text = text
                    }

                    onAccepted: root.accepted()

                    Keys.onEscapePressed: function(event) {
                        root.escapePressed()
                        event.accepted = true
                    }
                }
            }
        }
    }

    MouseArea {
        id: hoverArea
        anchors.fill: parent
        enabled: !root.isForced && root.effectiveEnabled
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        cursorShape: enabled ? Qt.IBeamCursor : Qt.ArrowCursor
        onPressed: function(mouse) {
            root.focusInput()
            mouse.accepted = false
        }
    }
}
