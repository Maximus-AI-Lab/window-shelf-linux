// Several windows hidden at the same edge: live copies to choose from.
import QtQuick
import org.kde.kwin as KWinParts

Window {
    id: previews
    property var host
    property var entries            // [{id, window}]
    property string side
    property var area
    readonly property bool across: side === "left" || side === "right"
    // As many as fit; the size shrinks before any is left out.
    readonly property real room: ((across ? area.height : area.width) - 48) / entries.length - 12
    readonly property real size: Math.max(90, Math.min(240, across ? (room - 34) * 1.6 : room - 16))
    color: "transparent"
    title: "window-shelf-previews"
    flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
    width: Math.ceil(grid.implicitWidth + 24); height: Math.ceil(grid.implicitHeight + 24)
    x: Math.round(side === "left" ? area.x + 8 : side === "right" ? area.x + area.width - width - 8 : area.x + (area.width - width) / 2)
    y: Math.round(side === "top" ? area.y + 8 : side === "bottom" ? area.y + area.height - height - 8 : area.y + (area.height - height) / 2)
    visible: true
    function leave() {
        if (host.previews === previews)
            host.previews = null;
        visible = false;
        destroy(50);
    }
    Timer {
        id: wait
        running: true
        interval: 4000
        onTriggered: previews.leave()
    }
    Rectangle {
        anchors.fill: parent
        radius: 16
        color: "#eb141418"
        HoverHandler {
            onHoveredChanged: {
                wait.interval = 500;
                if (hovered)
                    wait.stop();
                else
                    wait.restart();
            }
        }
        Grid {
            id: grid
            x: 12; y: 12
            spacing: 12
            columns: previews.across ? 1 : -1
            rows: previews.across ? -1 : 1
            Repeater {
                model: previews.entries
                Rectangle {
                    id: one
                    required property var modelData
                    readonly property var frame: modelData.window?.frameGeometry ?? Qt.rect(0, 0, 1, 1)
                    readonly property real part: Math.min((previews.size - 12) / Math.max(1, frame.width), previews.size * 0.62 / Math.max(1, frame.height), 1)
                    width: previews.size; height: column.implicitHeight + 12
                    radius: 8
                    color: over.hovered ? "#33ffffff" : "#14ffffff"
                    Column {
                        id: column
                        x: 6; y: 6; width: parent.width - 12
                        spacing: 6
                        KWinParts.WindowThumbnail {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: one.frame.width * one.part; height: one.frame.height * one.part
                            client: one.modelData.window
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            text: one.modelData.window?.caption ?? ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: "white"
                            font.pixelSize: 12
                        }
                    }
                    HoverHandler {
                        id: over
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            previews.host.send({type: "pick", id: one.modelData.id});
                            previews.leave();
                        }
                    }
                }
            }
        }
    }
}
