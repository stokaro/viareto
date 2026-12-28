// Only the tests link Qt Test. Delegates in a Repeater can have another
// object parent. Walk the items that the window actually displays.
#include "probe.h"

#include <QGuiApplication>
#include <QQuickItem>
#include <QQuickWindow>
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
        auto *item = findItem(window->contentItem(), key);
        if (!item)
            continue;
        const auto center = item->mapToScene(item->boundingRect().center()).toPoint();
        if (!QRect(QPoint(), window->size()).contains(center))
            return false;
        // The indices follow probe::Operation.
        switch (operation) {
        case 0:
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
        default:
            return false;
        }
    }
    return false;
}
}
