// Only the tests link Qt Test. Delegates in a Repeater can have another
// object parent. Walk the items that the window actually displays.
#include "probe.h"

#include <QCursor>
#include <QGuiApplication>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QtTest/qtestkeyboard.h>
#include <QtTest/qtestmouse.h>
#include <QTimer>

namespace {
QQuickItem *findItem(QQuickItem *item, const QString &name)
{
    if (!item->isVisible() || !item->isEnabled())
        return nullptr;
    if (item->objectName() == name && item->width() > 0 && item->height() > 0)
        return item;
    for (auto *child : item->childItems()) {
        if (auto *found = findItem(child, name))
            return found;
    }
    return nullptr;
}
}

namespace viareto {
bool tryControl(const QString &surface, const QString &key, int operation)
{
    for (auto *candidate : QGuiApplication::allWindows()) {
        auto *window = qobject_cast<QQuickWindow *>(candidate);
        if (!window || window->objectName() != surface || !window->isExposed())
            continue;
        if (operation == 44)
            return false;
        if (operation == 49 || operation == 50 || operation == 57) {
            const QSize size(key.section('x', 0, 0).toInt(), key.section('x', 1, 1).toInt());
            if (size.isEmpty())
                return false;
            if (operation == 50)
                window->resize(size);
            if (operation == 57 && window->devicePixelRatio() != qRound(window->devicePixelRatio()))
                return qAbs(window->width() - size.width()) <= 1 && qAbs(window->height() - size.height()) <= 1;
            return window->size() == size;
        }
        if (operation == 51) {
            window->showMaximized();
            return true;
        }
        if (operation == 52)
            return window->visibility() == QWindow::Maximized;
        if (operation == 53)
            return window->isActive();
        if (operation >= 15 && operation <= 17) {
            auto *panel = QGuiApplication::modalWindow();
            if (!panel || !panel->isExposed() || panel == window || !panel->title().contains(key))
                return false;
            if (operation == 17)
                return true;
            QTimer::singleShot(150, panel, [panel, operation] {
                QTest::keyClick(panel, operation == 15 ? Qt::Key_Return : Qt::Key_Escape);
            });
            return true;
        }
        if (operation == 35 || operation == 39) {
            if (surface == QStringLiteral("TrayMenu") && !window->isActive())
                continue;
            const auto sequence = QKeySequence::fromString(key, QKeySequence::PortableText);
            if (sequence.isEmpty())
                return false;
            QTimer::singleShot(0, window, [window, sequence, operation] {
                if (operation == 39) {
                    QKeyEvent repeat(QEvent::KeyPress, Qt::Key_1, Qt::NoModifier, QStringLiteral("1"), true);
                    QCoreApplication::sendEvent(window, &repeat);
                } else {
                    QTest::keySequence(window, sequence);
                }
            });
            return true;
        }
        const auto name = (operation == 38 || operation == 56) ? key.section('=', 0, 0) : key;
        auto *item = findItem(window->contentItem(), name);
        if (operation == 30)
            return !item;
        if (!item)
            continue;
        const auto center = item->mapToScene(item->boundingRect().center()).toPoint();
        if (!QRect(QPoint(), window->size()).contains(center))
            return false;
        // A new delegate receives its position and then its parent's
        // layout. Wait until its center stays put between two polls.
        static QPointer<QQuickItem> previous;
        static QPoint position;
        if (previous != item || position != center) {
            previous = item;
            position = center;
            return false;
        }
        // The indices follow probe::Operation.
        switch (operation) {
        case 0:
            return true;
        case 60: {
            if (QGuiApplication::platformName() != QStringLiteral("xcb")
                || !window->mask().contains(center))
                return false;
            const auto there = window->mapToGlobal(center);
            QCursor::setPos(there);
            return (there - QCursor::pos()).manhattanLength() <= 1
                && item->property("hovered").toBool();
        }
        case 59: {
            // The first menu must reach the pointer. The window also
            // has a transparent part reserved for a cascading submenu.
            const auto cursor = QCursor::pos();
            const auto here = window->mapFromGlobal(cursor);
            const auto row = item->mapRectToScene(item->boundingRect());
            auto *screen = QGuiApplication::screenAt(cursor);
            const QPoint outside(center.x() < window->width() / 2 ? window->width() - 20 : 20, 20);
            return screen && window->isActive() && window->mask().contains(center)
                && !window->mask().contains(outside)
                && screen->availableGeometry().adjusted(-1, -1, 1, 1).contains(window->geometry())
                && here.y() >= 0 && here.y() < window->height()
                && here.x() >= row.left() - 12 && here.x() <= row.right() + 12;
        }
        case 47:
        case 48: {
            const auto x11 = QGuiApplication::platformName() == QStringLiteral("xcb");
            if (!window->property("appeared").toBool() || (!x11 && !window->property("placed").toBool()))
                return false;
            const auto corner = x11 ? window->position() : window->property("offset").toPointF().toPoint();
            const auto pointer = x11 ? QCursor::pos() : QPoint(570, 430);
            if (operation == 47)
                return (corner + center - pointer).manhattanLength() <= 2 && window->isActive();
            return !QRect(corner, window->size()).contains(pointer) && !window->isActive();
        }
        case 45:
        case 46: {
            auto *label = findItem(window->contentItem(), QStringLiteral("label/") + key);
            auto *search = findItem(window->contentItem(), QStringLiteral("settingsSearch"));
            if (!label || !search || label->property("truncated").toBool())
                return false;
            const auto field = item->mapRectToScene(item->boundingRect());
            const auto words = label->mapRectToScene(label->boundingRect());
            const auto sidebar = search->mapRectToScene(search->boundingRect());
            const auto bounds = QRectF(QPointF(), QSizeF(window->size()));
            if (!bounds.contains(field) || !bounds.contains(words) || !bounds.contains(sidebar))
                return false;
            if (operation == 45)
                return sidebar.right() <= words.left() && words.right() <= field.left();
            return field.right() <= words.left() && words.right() <= sidebar.left();
        }
        case 36:
        case 37:
            return item->property("marked").isValid() && item->property("marked").toBool() == (operation == 36);
        case 38:
            return item->property("text").toString() == key.section('=', 1);
        case 43:
            QTimer::singleShot(0, window, [window, center] {
                QTest::mouseMove(window, center - QPoint(6, 0));
                QTest::mouseMove(window, center);
            });
            return true;
        case 41:
        case 42:
            QTimer::singleShot(0, window, [window, operation] {
                if (operation == 41)
                    QTest::keyPress(window, Qt::Key_Shift);
                else
                    QTest::keyRelease(window, Qt::Key_Shift);
            });
            return true;
        case 40:
            QTimer::singleShot(0, window, [window] { QTest::keyClick(window, Qt::Key_Escape); });
            return true;
        case 1:
            // Let the Rust callback return before delivering the mouse event.
            QTimer::singleShot(0, window, [window, center] {
                QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, center);
            });
            return true;
        case 2:
            QTimer::singleShot(0, item, [item] {
                if (auto *active = item->window()) {
                    item->forceActiveFocus();
                    QTest::keyClick(active, Qt::Key_End);
                }
            });
            return true;
        case 3:
        case 4:
            return item->property("checked").isValid()
                && item->property("checked").toBool() == (operation == 3);
        case 5:
        case 31:
            QTimer::singleShot(0, item, [item, operation] {
                if (auto *active = item->window()) {
                    item->forceActiveFocus();
                    if (operation == 5)
                        QTest::keyClick(active, Qt::Key_End, Qt::ControlModifier);
                    QTest::keyClick(active, Qt::Key_Z);
                }
            });
            return true;
        case 6:
            return item->hasActiveFocus() && item->property("cursorPosition").toInt() > 0
                && item->property("cursorPosition").toInt() == item->property("text").toString().size();
        case 7:
            QTimer::singleShot(0, item, [item] {
                if (auto *active = item->window()) {
                    item->forceActiveFocus();
                    QTest::keyClick(active, Qt::Key_Up);
                }
            });
            return true;
        case 56:
            return item->property("keySequence").value<QKeySequence>()
                == QKeySequence::fromString(key.section('=', 1), QKeySequence::PortableText);
        case 55:
            return item->property("recording").toBool();
        case 54:
        case 58:
            if (QGuiApplication::platformName() != QStringLiteral("xcb"))
                return false;
            for (auto *button : item->childItems()) {
                if (button->property("checkable").toBool()) {
                    if (operation == 58) {
                        button->forceActiveFocus();
                        return button->hasActiveFocus();
                    }
                    const auto at = button->mapToScene(button->boundingRect().center());
                    const auto there = window->mapToGlobal(at.toPoint());
                    QCursor::setPos(there);
                    return (there - QCursor::pos()).manhattanLength() <= 1
                        && button->property("hovered").toBool();
                }
            }
            return false;
        case 8:
            QTimer::singleShot(0, item, [item, window] {
                for (auto *button : item->childItems()) {
                    if (button->property("checkable").toBool()) {
                        const auto at = button->mapToScene(button->boundingRect().center());
                        QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, at.toPoint());
                        break;
                    }
                }
                QTest::keyPress(window, Qt::Key_Control);
                QTest::keyPress(window, Qt::Key_Alt, Qt::ControlModifier);
                // QTest normally sends zero as the scan code. Give the
                // physical key the same number as XKB does.
                const auto held = Qt::ControlModifier | Qt::AltModifier;
                for (auto type : {QEvent::KeyPress, QEvent::KeyRelease}) {
                    QKeyEvent key(type, Qt::Key_O, held, 32, 0, 0, QStringLiteral("o"));
                    QCoreApplication::sendEvent(window, &key);
                }
                QTest::keyRelease(window, Qt::Key_Alt, Qt::ControlModifier);
                QTest::keyRelease(window, Qt::Key_Control);
            });
            return true;
        case 9:
        case 18:
            QTimer::singleShot(0, item, [item, window, operation] {
                item->forceActiveFocus();
                for (char key : QByteArray(operation == 9 ? "primary browser" : "example chat"))
                    QTest::keyClick(window, key);
            });
            return true;
        case 10:
            return item->hasActiveFocus();
        case 11:
        case 12:
        case 13:
            QTimer::singleShot(0, item, [item, window, operation] {
                item->forceActiveFocus();
                if (operation == 11)
                    QTest::keyClick(window, Qt::Key_Down, Qt::ShiftModifier);
                else
                    QTest::keyClick(window, operation == 12 ? Qt::Key_Return : Qt::Key_Delete);
            });
            return true;
        case 14: {
            auto *last = findItem(window->contentItem(), QStringLiteral("rule/start"));
            if (!last)
                return false;
            const auto target = last->mapToScene(last->boundingRect().center()).toPoint();
            const auto distance = target.y() - center.y();
            QTimer::singleShot(0, window, [window, center, distance] {
                QTest::mousePress(window, Qt::LeftButton, Qt::NoModifier, center);
                for (int step = 1; step <= 8; ++step)
                    QTest::mouseMove(window, center + QPoint(0, distance * step / 8), 12);
                QTest::mouseRelease(window, Qt::LeftButton, Qt::NoModifier, center + QPoint(0, distance));
            });
            return true;
        }
        case 19:
            if (item->hasActiveFocus()) {
                QTimer::singleShot(0, window, [window] { QTest::keyClick(window, Qt::Key_Tab); });
                return false;
            }
            return true;
        case 34:
            return item->hasActiveFocus() && item->property("text").toString() == QStringLiteral("Work wiki");
        case 20:
            return item->property("text").toString() == QStringLiteral("Research wiki");
        case 21:
            return item->property("title").toString() == QStringLiteral("https://wiki.example/start");
        case 22:
        case 23:
        case 24:
            QTimer::singleShot(0, item, [item, window, operation] {
                item->forceActiveFocus();
                if (operation == 24)
                    QTest::keyClick(window, Qt::Key_Home);
                else
                    QTest::keyClick(window, operation == 22 ? Qt::Key_C : Qt::Key_F, Qt::ControlModifier);
            });
            return true;
        case 25:
            QTimer::singleShot(0, window, [window, center] {
                QTest::mouseClick(window, Qt::RightButton, Qt::NoModifier, center);
            });
            return true;
        case 26:
        case 27:
            return item->property("atYEnd").isValid()
                && item->property("atYEnd").toBool() == (operation == 26);
        case 28: {
            const auto height = item->property("contentHeight").toReal();
            return item->setProperty("contentY", height / 2);
        }
        case 29:
            return item->property("topRow").toInt() == 49;
        case 32:
        case 33: {
            static qreal before;
            if (operation == 33)
                return item->width() > before + 16;
            auto *header = findItem(window->contentItem(), QStringLiteral("opened/header"));
            if (!header)
                return false;
            before = item->width();
            const auto corner = item->mapToScene(QPointF(before, 0));
            const auto y = header->mapToScene(header->boundingRect().center()).y();
            const auto start = QPointF(corner.x(), y).toPoint();
            QTimer::singleShot(0, window, [window, start] {
                QTest::mouseMove(window, start);
                QTest::mousePress(window, Qt::LeftButton, Qt::NoModifier, start);
                for (int step = 1; step <= 8; ++step)
                    QTest::mouseMove(window, start + QPoint(5 * step, 0), 12);
                QTest::mouseRelease(window, Qt::LeftButton, Qt::NoModifier, start + QPoint(40, 0));
            });
            return true;
        }
        default:
            return false;
        }
    }
    return operation == 44;
}
}
