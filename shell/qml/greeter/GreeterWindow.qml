import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// The Skew login screen: the amber horizon wallpaper, a clock, and a card with the bird,
// the user and a password field. Several users: a row of name chips above.
Window {
    id: root

    visible: true
    visibility: Window.FullScreen
    width: 1280
    height: 800
    color: "#0E0E10"
    title: "Skew"

    property int selected: Math.max(0, users.findIndex(u => u.login === lastUser))
    readonly property string selectedLogin: users.length > 0 ? users[selected].login : manualUser.text
    property string message: ""
    property bool messageIsError: false
    readonly property string _birdHex: Forma.primary.toString().replace("#", "").slice(-6)

    function submit() {
        if (Greetd.busy || selectedLogin === "")
            return
        message = ""
        Greetd.login(selectedLogin, password.text)
    }

    Connections {
        target: Greetd
        function onFailed(text) {
            root.message = text
            root.messageIsError = true
            password.text = ""
            password.inputItem.forceActiveFocus()
            shake.restart()
        }
        function onInfo(text) {
            root.message = text
            root.messageIsError = false
        }
    }

    Image {
        anchors.fill: parent
        source: "file:///usr/share/backgrounds/skew/amber-horizon.jpg"
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        // A dim layer keeps the text readable on any wallpaper.
        Rectangle { anchors.fill: parent; color: "#0E0E10"; opacity: 0.45 }
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: parent.height * 0.12
        spacing: Forma.space1
        Text {
            id: clock
            anchors.horizontalCenter: parent.horizontalCenter
            font.family: Forma.fontFamily
            font.pixelSize: 72
            font.weight: Font.Light
            color: "#FFF4DF"
            text: Qt.formatTime(new Date(), "HH:mm")
        }
        Text {
            id: date
            anchors.horizontalCenter: parent.horizontalCenter
            font.family: Forma.fontFamily
            font.pixelSize: Forma.titleLarge
            color: "#FFF4DF"
            opacity: 0.8
            text: Qt.formatDate(new Date(), "dddd d MMMM")
        }
        Timer {
            interval: 1000; running: true; repeat: true
            onTriggered: {
                clock.text = Qt.formatTime(new Date(), "HH:mm")
                date.text = Qt.formatDate(new Date(), "dddd d MMMM")
            }
        }
    }

    Rectangle {
        id: card
        anchors.centerIn: parent
        anchors.verticalCenterOffset: parent.height * 0.08
        width: 380
        height: content.implicitHeight + 2 * Forma.space6
        radius: Forma.cornerXl
        color: Forma.surfaceContainer
        opacity: 0.97

        SequentialAnimation on anchors.horizontalCenterOffset {
            id: shake
            running: false
            NumberAnimation { to: -12; duration: 50 }
            NumberAnimation { to: 12; duration: 80 }
            NumberAnimation { to: -6; duration: 70 }
            NumberAnimation { to: 0; duration: 60 }
        }

        ColumnLayout {
            id: content
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Forma.space6
            spacing: Forma.space4

            Image {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: 64
                Layout.preferredHeight: 64
                source: "image://skew/bird/" + root._birdHex
                sourceSize: Qt.size(width, height)
                fillMode: Image.PreserveAspectFit
            }

            Flow {
                visible: users.length > 1
                Layout.fillWidth: true
                spacing: Forma.space2
                Repeater {
                    model: users
                    FormaChip {
                        text: modelData.name
                        selected: index === root.selected
                        onClicked: {
                            root.selected = index
                            password.inputItem.forceActiveFocus()
                        }
                    }
                }
            }

            Text {
                visible: users.length <= 1
                Layout.alignment: Qt.AlignHCenter
                font.family: Forma.fontFamily
                font.pixelSize: Forma.headlineSize
                color: Forma.onSurface
                text: users.length === 1 ? users[0].name : "Log in"
            }

            FormaTextField {
                id: manualUser
                visible: users.length === 0
                Layout.fillWidth: true
                placeholderText: "User name"
                onAccepted: password.inputItem.forceActiveFocus()
            }

            FormaTextField {
                id: password
                Layout.fillWidth: true
                placeholderText: "Password"
                echoMode: TextInput.Password
                enabled: !Greetd.busy
                onAccepted: root.submit()
            }

            Text {
                visible: root.message !== ""
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyLarge
                color: root.messageIsError ? Forma.error : Forma.onSurfaceVariant
                text: root.message
            }

            FormaButton {
                Layout.fillWidth: true
                text: Greetd.busy ? "Logging in…" : "Log in"
                enabled: !Greetd.busy
                onClicked: root.submit()
            }
        }
    }

    Row {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: Forma.space5
        spacing: Forma.space2
        FormaButton { variant: "tonal"; text: "Restart"; onClicked: Power.reboot() }
        FormaButton { variant: "tonal"; text: "Shut down"; onClicked: Power.powerOff() }
    }

    Component.onCompleted: password.inputItem.forceActiveFocus()
}
