#pragma once

#include <QQuickItem>
#include <QQuickWindow>
#include <QRegion>
#include <QtQml/qqmlregistration.h>

namespace viareto {
// On X11 without a compositor a transparent part of the window can
// appear black. Limit both painting and input to the visible menus.
class MenuShape : public QObject
{
    Q_OBJECT
    QML_ELEMENT
public:
    using QObject::QObject;

    Q_INVOKABLE void apply(QQuickWindow *host, const QVariantList &panels)
    {
        if (!host)
            return;
        QRegion area;
        for (const auto &panel : panels) {
            auto *item = panel.value<QQuickItem *>();
            if (item && item->window() == host)
                area += item->mapRectToScene(item->boundingRect()).toAlignedRect();
        }
        if (!area.isEmpty() && area != host->mask())
            host->setMask(area);
    }
};
}
