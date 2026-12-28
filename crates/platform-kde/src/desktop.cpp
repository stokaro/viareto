#include "desktop.h"

#include <QApplication>
#include <QCursor>
#include <QJsonDocument>
#include <QJsonObject>
#include <QScreen>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QStyleHints>
#include <QNetworkAccessManager>
#include <QQmlNetworkAccessManagerFactory>
#include <QQuickWindow>
#include <QQuickImageProvider>
#include <QQmlApplicationEngine>
#include <QQuickStyle>
#include <QTimer>
#include <QUrl>

namespace {
// Controls supplied by a style can choose rich text. A label, a title or a
// picture in the window must never turn into a request to an outside server.
class LocalImages final : public QNetworkAccessManager
{
public:
    using QNetworkAccessManager::QNetworkAccessManager;

protected:
    QNetworkReply *createRequest(Operation operation, const QNetworkRequest &request,
                                 QIODevice *body) override
    {
        const auto url = request.url();
        if (url.scheme() == QStringLiteral("qrc")
            || (url.isLocalFile() && url.authority().isEmpty()))
            return QNetworkAccessManager::createRequest(operation, request, body);
        return QNetworkAccessManager::createRequest(GetOperation, QNetworkRequest(QUrl()), nullptr);
    }
};

// The model supplies the modules and the quiet zone. Expose one local
// pixel per module. The view scales by an integer with filtering off.
class LinkCode final : public QQuickImageProvider
{
public:
    LinkCode() : QQuickImageProvider(QQuickImageProvider::Image) {}

    QImage requestImage(const QString &id, QSize *size, const QSize &) override
    {
        const auto slash = id.indexOf('/');
        if (slash < 1)
            return {};
        const auto side = id.left(slash).toInt();
        // A QR symbol has at most 177 modules plus its two four-module margins.
        if (side < 1 || side > 185 || id.size() - slash - 1 != side * side)
            return {};
        QImage image(side, side, QImage::Format_RGB32);
        for (int y = 0; y < side; ++y) {
            for (int x = 0; x < side; ++x) {
                const auto dot = id.at(slash + 1 + y * side + x);
                image.setPixel(x, y, dot == QLatin1Char('1') ? qRgb(0,0,0) : qRgb(255,255,255));
            }
        }
        if (size)
            *size = image.size();
        return image;
    }
};

// The menu uses the same PNG as the panel. Local bytes only.
class ProfileIcon final : public QQuickImageProvider
{
public:
    ProfileIcon() : QQuickImageProvider(QQuickImageProvider::Image) {}

    QImage requestImage(const QString &id, QSize *size, const QSize &) override
    {
        const auto bytes = QByteArray::fromBase64(id.toLatin1(), QByteArray::Base64UrlEncoding);
        const auto icon = QImage::fromData(bytes, "PNG");
        if (size)
            *size = icon.size();
        return icon;
    }
};

struct Factory final : public QQmlNetworkAccessManagerFactory
{
    QNetworkAccessManager *create(QObject *parent) override { return new LocalImages(parent); }
};

// KDE consumes a shortcut before the Qt Quick key handlers get it. Give
// the active recorder the physical position for that same combination.
// No key text is needed. Only an armed field receives the combination.
class Application final : public QApplication
{
public:
    using QApplication::QApplication;

    bool notify(QObject *receiver, QEvent *event) override
    {
        // Consume a second press on the original link before Qt Quick
        // gives it to a destination. Other windows receive every press.
        if ((event->type() == QEvent::MouseButtonPress || event->type() == QEvent::MouseButtonDblClick)
            && static_cast<QMouseEvent *>(event)->button() == Qt::LeftButton
            && qobject_cast<QQuickWindow *>(receiver) && receiver->property("appeared").toBool()) {
            const auto point = static_cast<QMouseEvent *>(event)->position();
            QVariant second;
            if (QMetaObject::invokeMethod(receiver, "secondClick", Qt::DirectConnection,
                    Q_RETURN_ARG(QVariant, second), Q_ARG(QVariant, point.x()), Q_ARG(QVariant, point.y()),
                    Q_ARG(QVariant, styleHints()->mouseDoubleClickInterval()),
                    Q_ARG(QVariant, styleHints()->mouseDoubleClickDistance())) && second.toBool()) {
                event->accept();
                return true;
            }
        }
        // A Qt Quick menu normally closes on Alt to return to a menu
        // bar. The tray has no bar. Alt shows alternate commands, and
        // may also be the first part of the shortcut that toggles it.
        if ((event->type() == QEvent::KeyPress || event->type() == QEvent::KeyRelease)
            && receiver == focusWindow() && static_cast<QKeyEvent *>(event)->key() == Qt::Key_Alt
            && receiver->property("showsCommands").toBool()) {
            receiver->setProperty("alternate", event->type() == QEvent::KeyPress);
            event->accept();
            return true;
        }
        if ((event->type() == QEvent::KeyPress || event->type() == QEvent::KeyRelease)
            && receiver == focusWindow()) {
            auto *recorder = receiver->property("recordingShortcut").value<QObject *>();
            if (recorder) {
                auto *key = static_cast<QKeyEvent *>(event);
                // The KDE field can finish on the press. Keep the keys
                // paused until the same physical key has come up.
                if (event->type() == QEvent::KeyPress && key->nativeScanCode()
                    && key->nativeScanCode() == recorder->property("scan").toUInt()
                    && recorder->property("pending").toBool()) {
                    QMetaObject::invokeMethod(recorder, "stillDown", Qt::DirectConnection);
                    event->accept();
                    return true;
                }
                if (key->isAutoRepeat()) {
                    event->accept();
                    return true;
                }
                if (event->type() == QEvent::KeyRelease) {
                    if (key->nativeScanCode() && key->nativeScanCode() == recorder->property("scan").toUInt())
                        QMetaObject::invokeMethod(recorder, "keyUp", Qt::DirectConnection);
                    return QApplication::notify(receiver, event);
                }
                if (recorder->property("pending").toBool())
                    return QApplication::notify(receiver, event);
                switch (key->key()) {
                case Qt::Key_Shift:
                case Qt::Key_Meta:
                case Qt::Key_Alt:
                case Qt::Key_AltGr:
                case Qt::Key_Control:
                    break;
                default:
                    recorder->setProperty("logicalKey", key->key());
                    recorder->setProperty("scan", key->nativeScanCode());
                    recorder->setProperty("held", static_cast<int>(key->modifiers()));
                }
            }
        }
        return QApplication::notify(receiver, event);
    }
};
}

namespace viareto {
int runDesktop(bool check)
{
    // A link or a command from the desktop must never be an option to Qt.
    int count = 1;
    char name[] = "viareto";
    char *args[] = {name, nullptr};
    Application app(count, args);
    const auto platform = app.platformName();
    if (platform != QStringLiteral("xcb") && !platform.startsWith(QStringLiteral("wayland")))
        return 1;
    app.setApplicationDisplayName(QStringLiteral("Viareto"));
    app.setDesktopFileName(QStringLiteral("com.stokaro.viareto"));
    app.setQuitOnLastWindowClosed(false);
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));

    Factory factory;
    QQmlApplicationEngine engine;
    engine.setNetworkAccessManagerFactory(&factory);
    engine.addImageProvider(QStringLiteral("viareto-code"), new LinkCode);
    engine.addImageProvider(QStringLiteral("viareto-profile"), new ProfileIcon);
    engine.load(QUrl(QStringLiteral("qrc:/qt/qml/com/stokaro/viareto/qml/Main.qml")));
    // The resource is local. Failure must not leave a process with no windows.
    if (engine.rootObjects().isEmpty())
        return 1;
    // The check quits from a GLib idle handler. A Qt build without
    // GLib integration cannot serve the Linux session bus here.
    if (check)
        QTimer::singleShot(3000, &app, [] { QCoreApplication::exit(1); });
    return app.exec();
}

bool isX11()
{
    return QGuiApplication::platformName() == QStringLiteral("xcb");
}

// Qt expresses all of these in the same logical coordinates as
// QQuickWindow. Wayland has no global pointer position.
QString xPointer()
{
    if (!isX11())
        return {};
    const auto at = QCursor::pos();
    auto *screen = QGuiApplication::screenAt(at);
    if (!screen)
        return {};
    const auto area = screen->availableGeometry();
    if (area.isEmpty())
        return {};
    const auto pair = [](int x, int y) {
        return QJsonObject{{QStringLiteral("x"), x}, {QStringLiteral("y"), y}};
    };
    const QJsonObject spot{
        {QStringLiteral("index"), int(QGuiApplication::screens().indexOf(screen))},
        {QStringLiteral("pointer"), pair(at.x(), at.y())},
        {QStringLiteral("origin"), pair(area.x(), area.y())},
        {QStringLiteral("size"), pair(area.width(), area.height())},
    };
    return QString::fromUtf8(QJsonDocument(spot).toJson(QJsonDocument::Compact));
}

bool closeMenu()
{
    for (auto *window : QGuiApplication::allWindows()) {
        if (window->isVisible() && window->property("showsCommands").toBool())
            return QMetaObject::invokeMethod(window, "closeCommands", Qt::DirectConnection);
    }
    return false;
}

quint8 panelModifiers()
{
    if (!isX11())
        return 0;
    const auto held = QGuiApplication::queryKeyboardModifiers();
    return (held.testFlag(Qt::ControlModifier) ? 1 : 0)
         | (held.testFlag(Qt::AltModifier) ? 2 : 0)
         | (held.testFlag(Qt::ShiftModifier) ? 4 : 0)
         | (held.testFlag(Qt::MetaModifier) ? 8 : 0);
}

int keyboardModifiers()
{
    return static_cast<int>(QGuiApplication::keyboardModifiers());
}

QString localPath(const QString &url)
{
    const QUrl location(url, QUrl::StrictMode);
    if (!location.isValid() || !location.isLocalFile() || !location.authority().isEmpty()
        || location.hasQuery() || location.hasFragment())
        return {};
    const auto path = location.toLocalFile();
    if (!path.startsWith('/') || path.startsWith(QStringLiteral("//")) || path.contains(QChar::Null))
        return {};
    return path;
}

void endDesktop()
{
    QCoreApplication::quit();
}
}
