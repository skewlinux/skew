import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

Item {
    id: root

    property bool _opened: true

    function prepareOpen() {
        SessionActions.clearStatus()
        SearchModel.reload()
        SearchModel.query = ""
        SearchModel.categoryFilter = "all"
        SearchModel.selectedIndex = 0
        _opened = false
        entranceSpring.snap(0.0)
        _opened = true
        searchField.focusInput()
    }

    function activateSelected() {
        if (SearchModel.count <= 0)
            return
        var idx = SearchModel.selectedIndex >= 0 ? SearchModel.selectedIndex : 0
        if (SearchModel.activate(idx)) {
            ShellUI.closeSearch()
        }
    }

    FormaSpring {
        id: entranceSpring
        target: root._opened ? 1.0 : 0.0
        preset: "snappy"
    }

    Connections {
        target: SearchModel
        function onQueryChanged() {
            if (searchField.text !== SearchModel.query) {
                searchField.text = SearchModel.query
            }
        }
        function onSelectedIndexChanged() {
            if (SearchModel.selectedIndex >= 0 && SearchModel.selectedIndex < resultsList.count) {
                resultsList.positionViewAtIndex(SearchModel.selectedIndex, ListView.Contain)
            }
        }
    }

    // Dimming scrim
    Rectangle {
        anchors.fill: parent
        color: Forma.withAlpha(Forma.scrim, 0.45 * entranceSpring.value)

        MouseArea {
            anchors.fill: parent
            onClicked: ShellUI.closeSearch()
        }
    }

    // Launcher card anchored near upper third of screen
    FormaSurface {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(Forma.space6, Math.round(parent.height * 0.16))
        width: Math.min(parent.width - Forma.space6, Forma.space8 * 19)
        height: Math.min(parent.height - y - Forma.space6, cardContent.implicitHeight + Forma.space4 * 2)
        level: 4
        cornerToken: "xl"
        innerPadding: 0
        opacity: entranceSpring.value
        scale: 0.96 + 0.04 * entranceSpring.value

        Keys.onUpPressed: function(event) {
            SearchModel.moveSelection(-1)
            event.accepted = true
        }
        Keys.onDownPressed: function(event) {
            SearchModel.moveSelection(1)
            event.accepted = true
        }
        Keys.onEscapePressed: function(event) {
            ShellUI.closeSearch()
            event.accepted = true
        }
        Keys.onReturnPressed: function(event) {
            if (!searchField.inputItem.activeFocus) {
                root.activateSelected()
                event.accepted = true
            }
        }
        Keys.onEnterPressed: function(event) {
            if (!searchField.inputItem.activeFocus) {
                root.activateSelected()
                event.accepted = true
            }
        }

        // Absorb clicks inside the card
        MouseArea {
            anchors.fill: parent
            onClicked: function(mouse) { mouse.accepted = true }
        }

        ColumnLayout {
            id: cardContent
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: Forma.space4
            spacing: Forma.space3

            FormaTextField {
                id: searchField
                Layout.fillWidth: true
                placeholderText: "Search apps, settings, desktop modes..."
                leadingGlyph: "\u25CE"
                onTextChanged: {
                    if (SearchModel.query !== text) {
                        SearchModel.query = text
                    }
                }
                onAccepted: root.activateSelected()
                onEscapePressed: ShellUI.closeSearch()
            }

            // Category filter chips
            Row {
                Layout.fillWidth: true
                spacing: Forma.space2

                Repeater {
                    model: [
                        { label: "All", key: "all" },
                        { label: "Apps", key: "apps" },
                        { label: "Modes", key: "modes" },
                        { label: "Settings", key: "settings" },
                        { label: "Install", key: "install" },
                        { label: "Power", key: "power" }
                    ]

                    FormaChip {
                        required property var modelData
                        text: modelData.label
                        selected: SearchModel.categoryFilter === modelData.key
                        onClicked: {
                            SearchModel.categoryFilter = modelData.key
                            searchField.focusInput()
                        }
                    }
                }
            }

            // Inline status banner
            Rectangle {
                visible: SessionActions.statusMessage !== ""
                Layout.fillWidth: true
                implicitHeight: statusText.implicitHeight + Forma.space3
                radius: Forma.radius("sm", width, height)
                color: Forma.primaryContainer
                border.width: 1
                border.color: Forma.withAlpha(Forma.primary, 0.35)

                Text {
                    id: statusText
                    anchors.fill: parent
                    anchors.margins: Forma.space2
                    text: SessionActions.statusMessage
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodySmall
                    color: Forma.onPrimaryContainer
                    wrapMode: Text.WordWrap
                    verticalAlignment: Text.AlignVCenter
                }
            }

            // Results list
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: SearchModel.count > 0
                                        ? Math.min(Forma.space8 * 11, Math.max(Forma.space8 * 2, resultsList.contentHeight))
                                        : Forma.space8 * 2

                ListView {
                    id: resultsList
                    anchors.fill: parent
                    visible: SearchModel.count > 0
                    model: SearchModel
                    currentIndex: SearchModel.selectedIndex
                    spacing: Forma.space1
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    delegate: Item {
                        id: resultDelegate
                        required property int index
                        required property string name
                        required property string subtitle
                        required property string category
                        required property string badge
                        required property string glyph
                        required property string actionId
                        required property string itemId

                        width: resultsList.width
                        height: menuItem.implicitHeight

                        FormaMenuItem {
                            id: menuItem
                            anchors.fill: parent
                            leadingGlyph: resultDelegate.glyph
                            leadingImage: resultDelegate.category === "apps"
                                ? "image://appicon/" + encodeURIComponent(resultDelegate.itemId) : ""
                            text: resultDelegate.name
                            subtitle: resultDelegate.subtitle
                            trailingText: resultDelegate.badge
                            selected: resultDelegate.index === SearchModel.selectedIndex
                            onClicked: {
                                SearchModel.selectedIndex = resultDelegate.index
                                if (SearchModel.activate(resultDelegate.index)) {
                                    ShellUI.closeSearch()
                                }
                            }
                        }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    visible: SearchModel.count === 0
                    text: "No matching results"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyMedium
                    color: Forma.onSurfaceVariant
                }
            }
        }
    }
}
