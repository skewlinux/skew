import QtQuick
import Skew.Forma 1.0

Item {
    id: root

    property real value: 0.0
    property bool indeterminate: false
    property bool circular: false

    property real animPhase: 0.0

    readonly property real clampedValue: Math.max(0.0, Math.min(1.0, value))
    readonly property color primaryColor: Forma.primary
    readonly property color trackColor: Forma.surfaceContainerHighest

    FormaSpring {
        id: valueSpring
        target: root.clampedValue
        preset: "gentle"
        onValueChanged: {
            if (root.circular)
                circularCanvas.requestPaint()
        }
    }

    FrameAnimation {
        running: root.indeterminate && root.visible && Forma.motionLevel !== "off"
        onTriggered: {
            var speed = Forma.motionLevel === "reduced" ? 0.35 : (Forma.motionLevel === "playful" ? 0.95 : 0.70)
            root.animPhase = (root.animPhase + frameTime * speed) % 1.0
            if (root.circular)
                circularCanvas.requestPaint()
        }
    }

    onPrimaryColorChanged: if (circular) circularCanvas.requestPaint()
    onTrackColorChanged: if (circular) circularCanvas.requestPaint()
    onIndeterminateChanged: if (circular) circularCanvas.requestPaint()
    onCircularChanged: if (circular) circularCanvas.requestPaint()

    implicitWidth: circular ? (Forma.space8 + Forma.space2) : (Forma.space8 * 5)
    implicitHeight: circular ? (Forma.space8 + Forma.space2) : (Forma.space1 * 1.5)

    Rectangle {
        id: linearTrack
        visible: !root.circular
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: Forma.space1 * 1.5
        radius: Forma.radius("full", width, height)
        color: root.trackColor
        clip: true

        Rectangle {
            id: linearFill
            height: parent.height
            radius: parent.radius
            color: root.primaryColor
            x: {
                if (!root.indeterminate) return 0
                if (Forma.motionLevel === "off") return linearTrack.width * 0.325
                var head = root.animPhase * 1.4
                var tail = Math.max(0.0, head - 0.4)
                return Math.min(1.0, tail) * linearTrack.width
            }
            width: {
                if (!root.indeterminate) return linearTrack.width * valueSpring.value
                if (Forma.motionLevel === "off") return linearTrack.width * 0.35
                var head = root.animPhase * 1.4
                var tail = Math.max(0.0, head - 0.4)
                return Math.max(0, (Math.min(1.0, head) - Math.min(1.0, tail)) * linearTrack.width)
            }
        }
    }

    Canvas {
        id: circularCanvas
        visible: root.circular
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height)
        height: width

        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        Component.onCompleted: if (root.circular) requestPaint()

        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var stroke = Forma.space1
            var cx = width / 2
            var cy = height / 2
            var r = Math.max(1, (Math.min(width, height) - stroke) / 2)

            ctx.lineWidth = stroke
            ctx.lineCap = "round"

            ctx.strokeStyle = root.trackColor
            ctx.beginPath()
            ctx.arc(cx, cy, r, 0, Math.PI * 2, false)
            ctx.stroke()

            var startAngle = -Math.PI / 2
            var sweep = 0
            if (root.indeterminate) {
                if (Forma.motionLevel === "off") {
                    sweep = Math.PI * 0.65
                } else {
                    startAngle = -Math.PI / 2 + root.animPhase * Math.PI * 2
                    sweep = Math.PI * (0.35 + 0.45 * (0.5 - 0.5 * Math.cos(root.animPhase * Math.PI * 2)))
                }
            } else {
                sweep = valueSpring.value * Math.PI * 2
            }

            if (sweep > 0.005) {
                ctx.strokeStyle = root.primaryColor
                ctx.beginPath()
                ctx.arc(cx, cy, r, startAngle, startAngle + sweep, false)
                ctx.stroke()
            }
        }
    }
}
