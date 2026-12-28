// The other targets build the workspace without Qt.
#[cfg(all(target_os = "linux", feature = "qt"))]
fn main() {
    use cxx_qt_build::{CxxQtBuilder, QmlModule};

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let module = QmlModule::new("com.stokaro.viareto").qml_files([
        "qml/Main.qml",
        "qml/Preferences.qml",
        "qml/FrameWindow.qml",
        "qml/RecordsWindow.qml",
        "qml/BrowserPicker.qml",
        "qml/LayerPicker.qml",
        "qml/FindPointer.qml",
        "qml/TrayWindow.qml",
        "qml/TrayMessage.qml",
        "qml/Destination.qml",
        "qml/LinkChecks.qml",
        "qml/Field.qml",
        "qml/Sections.qml",
        "qml/Question.qml",
        "qml/Applications.qml",
        "qml/FilePanel.qml",
        "qml/LineItems.qml",
        "qml/ContextMenu.qml",
        "qml/Recorder.qml",
        "qml/ActionButton.qml",
    ]);
    let builder = CxxQtBuilder::new_qml_module(module)
        .qt_module("Gui")
        .qt_module("Network")
        .qt_module("Widgets")
        .qt_module("Quick")
        .qt_module("Qml")
        .qt_module("QuickControls2")
        .file("src/native.rs")
        .cpp_file("src/desktop.cpp")
        .cpp_file("src/icons.cpp")
        .cpp_file("src/menushape.h")
        .cpp_file("src/records.h");
    #[cfg(feature = "probe")]
    let builder = builder.qt_module("Test").cpp_file("src/probe.cpp");
    builder.build();
}

#[cfg(not(all(target_os = "linux", feature = "qt")))]
fn main() {}
