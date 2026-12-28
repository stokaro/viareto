import QtQuick
import QtCore
import QtQuick.Dialogs as Native

Item {
    id: panel
    required property var window
    readonly property var description: window.view.dialog
    readonly property string purpose: description?.purpose ?? ""
    function done(url) {
        const path = window.controller.localFile(url.toString())
        if (path.length > 0)
            window.submit("file", description.key, path)
        else
            window.submit("close")
    }
    Component.onCompleted: {
        if (purpose === "folder") {
            folder.open()
        } else {
            if (purpose === "save")
                file.selectedFile = StandardPaths.writableLocation(StandardPaths.DocumentsLocation) + "/" + encodeURIComponent(description.name)
            file.open()
        }
    }
    Native.FolderDialog {
        id: folder
        currentFolder: StandardPaths.writableLocation(StandardPaths.HomeLocation)
        title: panel.description?.title ?? ""
        acceptLabel: panel.description?.accept ?? ""
        onAccepted: panel.done(selectedFolder)
        onRejected: panel.window.submit("close")
    }
    Native.FileDialog {
        id: file
        title: panel.description?.title ?? ""
        nameFilters: panel.description?.filters ?? []
        acceptLabel: panel.description?.accept ?? ""
        fileMode: panel.purpose === "save" ? Native.FileDialog.SaveFile : Native.FileDialog.OpenFile
        onAccepted: panel.done(selectedFile)
        onRejected: panel.window.submit("close")
    }
}
