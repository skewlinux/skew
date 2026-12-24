import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Region & Language through systemd-localed (localectl): the system language
// and formats (LANG). Applies from the next login; asks for an administrator
// password (polkit).
ControlPage {
    id: page
    title: "Region & Language"

    property string lang: ""
    property var locales: []
    property string error: ""
    property string notice: ""

    function refresh() {
        Sys.run("localectl", ["status"], function (r) {
            const m = /LANG=([^\s]+)/.exec(r.out)
            page.lang = m ? m[1] : "not set"
        })
        Sys.run("localectl", ["list-locales"], (r) => page.locales = r.out.split("\n").filter(l => l !== ""))
    }
    Component.onCompleted: refresh()

    ErrorBanner { message: page.error }
    SettingRow { label: "Language"; Text { text: page.lang; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    Text {
        visible: page.notice !== ""
        text: page.notice
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.primary
    }
    SectionTitle {
        text: "Change language and formats"
        detail: "Languages installed on this system. The change applies the next time you log in."
    }
    Repeater {
        model: page.locales
        ItemCard {
            title: modelData
            highlighted: modelData === page.lang
            FormaButton {
                visible: modelData !== page.lang
                variant: "tonal"; text: "Use"
                onClicked: Sys.run("localectl", ["set-locale", "LANG=" + modelData], function (r) {
                    if (r.code !== 0) page.error = (r.err || r.out).trim()
                    else page.notice = "Log out and back in to use " + modelData + "."
                    page.refresh()
                }, "", 120000)
            }
        }
    }
}
