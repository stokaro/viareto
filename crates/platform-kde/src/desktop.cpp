#include "desktop.h"

#include <QApplication>
#include <QQmlApplicationEngine>
#include <QQuickStyle>

namespace viareto {
int runDesktop()
{
    // A link or a command from the desktop must never be an option to Qt.
    int count = 1;
    char name[] = "viareto";
    char *args[] = {name, nullptr};
    QApplication app(count, args);
    app.setApplicationDisplayName(QStringLiteral("Viareto"));
    app.setDesktopFileName(QStringLiteral("com.stokaro.viareto"));
    app.setQuitOnLastWindowClosed(false);
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));

    QQmlApplicationEngine engine;
    engine.load(QUrl(QStringLiteral("qrc:/qt/qml/com/stokaro/viareto/qml/Main.qml")));
    // The resource is local. Failure must not leave a process with no windows.
    if (engine.rootObjects().isEmpty())
        return 1;
    return app.exec();
}

void endDesktop()
{
    QCoreApplication::quit();
}
}
