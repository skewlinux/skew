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

    FormaSpring {
        id: checkSpring
        target: root.isChecked ? 1.0 : 0.0
        preset: "snappy"
    }

    implicitWidth: rowLayout.implicitWidth
    implicitHeight: Math.max(Forma.space8, rowLayout.implicitHeight)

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
        spacing: root.text !== "" ? Forma.space2 : 0

        Item {
            Layout.preferredWidth: Forma.space8
            Layout.preferredHeight: Forma.space8

            Rectangle {
                id: halo
                anchors.fill: parent
                radius: Forma.radius("full", width, height)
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
                id: focusRing
                visible: root.isFocused
                anchors.fill: box
                anchors.margins: -Forma.space1
                color: "transparent"
                border.width: 2
                border.color: Forma.primary
                radius: box.radius > 0 ? box.radius + Forma.space1 : 0
            }

            Rectangle {
                id: box
                anchors.centerIn: parent
                width: Forma.space5
                height: Forma.space5
                radius: Forma.radius("xs", width, height)
                color: {
                    if (root.isDisabled)
                        return root.isChecked ? Forma.withAlpha(Forma.onSurface, 0.38) : "transparent"
                    return root.isChecked ? Forma.primary : "transparent"
                }
                border.width: root.isChecked ? 0 : 2
                border.color: {
                    if (root.isDisabled)
                        return Forma.withAlpha(Forma.onSurface, 0.38)
                    return (root.isHovered || root.isPressed || root.isFocused)
                           ? Forma.onSurface
                           : Forma.onSurfaceVariant
                }

                Canvas {
                    id: checkCanvas
                    anchors.fill: parent
                    opacity: checkSpring.value
                    visible: opacity > 0.01

                    readonly property color strokeColor: root.isDisabled ? Forma.surface : Forma.onPrimary

                    onStrokeColorChanged: requestPaint()
                    onOpacityChanged: requestPaint()
                    onWidthChanged: requestPaint()
                    onHeightChanged: requestPaint()

                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.reset()
                        ctx.strokeStyle = strokeColor
                        ctx.lineWidth = 2
                        ctx.lineCap = "round"
                        ctx.lineJoin = "round"
                        ctx.beginPath()
                        ctx.moveTo(width * 0.24, height * 0.52)
                        ctx.lineTo(width * 0.43, height * 0.72)
                        ctx.lineTo(width * 0.78, height * 0.30)
                        ctx.stroke()
                    }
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
