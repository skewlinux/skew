// Shown while Skew installs. Plain facts about what is being set up; no
// promises about features that do not exist yet.
import QtQuick 2.15
import calamares.slideshow 1.0

Presentation {
    id: presentation

    function onActivate() { timer.running = true }
    function onLeave() { timer.running = false }

    Timer {
        id: timer
        interval: 9000
        repeat: true
        onTriggered: presentation.goToNextSlide()
    }

    Rectangle { anchors.fill: parent; color: "#0E0E10"; z: -1 }

    Slide {
        Image {
            id: lockup
            source: "skew-lockup.png"
            fillMode: Image.PreserveAspectFit
            width: parent.width * 0.42
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: parent.top
            anchors.topMargin: parent.height * 0.22
        }
        Text {
            anchors.top: lockup.bottom
            anchors.topMargin: 28
            anchors.horizontalCenter: parent.horizontalCenter
            text: "One system, every workflow."
            color: "#E8E6E3"
            font.pixelSize: 20
        }
    }
    Slide {
        Text {
            anchors.centerIn: parent
            width: parent.width * 0.7
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: "#E8E6E3"
            font.pixelSize: 18
            text: "Classic, Modern or Tiling: switch desktop modes any time in Skew Control → Desktop. Your shortcut preset can be changed there too."
        }
    }
    Slide {
        Text {
            anchors.centerIn: parent
            width: parent.width * 0.7
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            color: "#E8E6E3"
            font.pixelSize: 18
            text: "No account, no telemetry. Everything Skew sets up works offline, and updates come through APT like the rest of Debian."
        }
    }
}
