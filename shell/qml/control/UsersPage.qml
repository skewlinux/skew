import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Users: your account and its password. The password is changed with
// chpasswd through pkexec (polkit asks for an administrator password); the
// new one goes on chpasswd's stdin, never on a command line.
ControlPage {
    id: page
    title: "Users"

    property string login: Sys.userName()
    property string fullName: ""
    property bool admin: false
    property var others: []
    property string error: ""
    property string notice: ""

    function refresh() {
        Sys.run("getent", ["passwd", page.login], function (r) {
            const f = r.out.trim().split(":")
            page.fullName = (f[4] || "").split(",")[0] || page.login
        })
        Sys.run("id", ["-nG", page.login], (r) => page.admin = r.out.split(/\s+/).includes("sudo"))
        Sys.run("getent", ["passwd"], function (r) {
            page.others = r.out.split("\n").map(l => l.split(":"))
                .filter(f => f.length >= 7 && parseInt(f[2]) >= 1000 && parseInt(f[2]) < 60000 && !/nologin|false$/.test(f[6]) && f[0] !== page.login)
                .map(f => ({ login: f[0], name: (f[4] || "").split(",")[0] || f[0] }))
        })
    }
    Component.onCompleted: refresh()

    ErrorBanner { message: page.error }
    ItemCard {
        title: page.fullName
        detail: page.login + (page.admin ? " · Administrator" : " · Standard user")
        highlighted: true
    }

    SectionTitle { text: "Change password"; detail: "Any length works; short passwords are easy to guess." }
    FormaTextField { id: pw1; Layout.fillWidth: true; placeholderText: "New password"; echoMode: TextInput.Password }
    FormaTextField { id: pw2; Layout.fillWidth: true; placeholderText: "Repeat new password"; echoMode: TextInput.Password; onAccepted: change.clicked() }
    Text {
        visible: pw2.text !== "" && pw1.text !== pw2.text
        text: "The passwords do not match."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.error
    }
    Text {
        visible: page.notice !== ""
        text: page.notice
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.primary
    }
    FormaButton {
        id: change
        text: "Change password"
        enabled: pw1.text !== "" && pw1.text === pw2.text && pw1.text.indexOf("\n") < 0
        onClicked: Sys.run("pkexec", ["/usr/sbin/chpasswd"], function (r) {
            if (r.code === 0) { page.notice = "Password changed."; page.error = ""; pw1.text = ""; pw2.text = "" }
            else page.error = r.code === 126 || r.code === 127 ? "Not changed: the administrator password was not given." : (r.err || r.out).trim()
        }, page.login + ":" + pw1.text + "\n", 180000)
    }

    SectionTitle { visible: page.others.length > 0; text: "Other users" }
    Repeater {
        model: page.others
        ItemCard { title: modelData.name; detail: modelData.login }
    }
}
