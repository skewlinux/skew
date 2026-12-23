import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Notification cards, newest on top, in a top-right overlay. Only the cards
// take input: the orchestrator limits the window's input region to the stack
// height reported here, so the empty part never blocks clicks underneath.
Item {
    id: root

    readonly property real cardWidth: width - Forma.space4 * 2

    Column {
        id: stack
        x: Forma.space4
        y: Forma.space4
        width: root.cardWidth
        spacing: Forma.space3
        onHeightChanged: ShellUI.setNotificationInputHeight(Math.ceil(height + Forma.space4 * 2))

        Repeater {
            model: Notifications
            delegate: Item {
                id: card
                required property int notificationId
                required property string appName
                required property string summary
                required property string body
                required property var actions
                required property int urgency

                width: stack.width
                height: surface.height
                opacity: appear.value
                // Slides in from the right edge; instant when motion is off.
                transform: Translate { x: (1 - appear.value) * Forma.space8 }

                FormaSpring { id: appear; preset: "gentle"; target: 1.0 }

                readonly property var defaultAction: {
                    for (var i = 0; i < actions.length; ++i)
                        if (actions[i].key === "default") return actions[i]
                    return null
                }
                readonly property var buttons: actions.filter(a => a.key !== "default")

                FormaSurface {
                    id: surface
                    width: parent.width
                    height: content.implicitHeight + Forma.space4 * 2
                    level: 3
                    cornerToken: "lg"
                    fillColor: Forma.surfaceContainerHigh
                    borderColor: card.urgency === 2 ? Forma.error : Forma.outlineVariant
                    borderWidth: card.urgency === 2 ? 2 : 1

                    // Clicking the card runs its default action, else dismisses.
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: card.defaultAction ? Notifications.invokeAction(card.notificationId, "default")
                                                      : Notifications.dismiss(card.notificationId)
                    }

                    ColumnLayout {
                        id: content
                        x: Forma.space4
                        y: Forma.space4
                        width: parent.width - Forma.space4 * 2
                        spacing: Forma.space1

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                text: card.appName !== "" ? card.appName : "Notification"
                                elide: Text.ElideRight
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelMedium
                                color: Forma.onSurfaceVariant
                            }
                            FormaButton {
                                variant: "icon"
                                iconGlyph: "✕"
                                compact: true
                                Accessible.name: "Dismiss"
                                onClicked: Notifications.dismiss(card.notificationId)
                            }
                        }
                        Text {
                            Layout.fillWidth: true
                            visible: text !== ""
                            text: card.summary
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.titleSmall
                            font.weight: Font.DemiBold
                            color: Forma.onSurface
                        }
                        Text {
                            Layout.fillWidth: true
                            visible: text !== ""
                            text: card.body
                            wrapMode: Text.Wrap
                            maximumLineCount: 4
                            elide: Text.ElideRight
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodyMedium
                            color: Forma.onSurfaceVariant
                        }
                        RowLayout {
                            visible: card.buttons.length > 0
                            Layout.topMargin: Forma.space2
                            spacing: Forma.space2
                            Repeater {
                                model: card.buttons
                                FormaButton {
                                    variant: "tonal"
                                    compact: true
                                    text: modelData.label
                                    onClicked: Notifications.invokeAction(card.notificationId, modelData.key)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
