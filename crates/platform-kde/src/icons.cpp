// The panel needs a picture for a profile badge or for a marked browser
// icon. All widgets and the menu itself are drawn by the desktop.
#include "desktop.h"

#include <QApplication>
#include <QBuffer>
#include <QIcon>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPainter>
#include <QPalette>
#include <QUrl>

namespace {
QIcon icon(const QString &name)
{
    if (name.startsWith(QStringLiteral("file:"))) {
        const QUrl url(name);
        if (!url.isLocalFile() || !url.host().isEmpty())
            return {};
        return QIcon(url.toLocalFile());
    }
    return QIcon::fromTheme(name);
}

void badge(QPainter &painter, int side, const QJsonObject &spec)
{
    const auto area = QRect(side / 2, side / 2, side / 2, side / 2);
    const auto photo = icon(spec.value("icon").toString());
    if (!photo.isNull()) {
        photo.paint(&painter, area);
        return;
    }
    auto color = QColor(spec.value("color").toString());
    if (!color.isValid())
        color = QApplication::palette().color(QPalette::Highlight);
    painter.setPen(Qt::NoPen);
    painter.setBrush(color);
    painter.drawEllipse(area);
    auto font = QApplication::font();
    font.setBold(true);
    font.setPixelSize(side / 4);
    painter.setFont(font);
    painter.setPen(qGray(color.rgb()) < 128 ? Qt::white : Qt::black);
    painter.drawText(area, Qt::AlignCenter, spec.value("label").toString());
}

void mark(QPainter &painter, int side, const QJsonObject &spec)
{
    const QPointF center(side * spec.value("x").toDouble(), side * spec.value("y").toDouble());
    const auto clear = side * spec.value("free").toDouble();
    const auto radius = side * spec.value("radius").toDouble();
    painter.setPen(Qt::NoPen);
    painter.setBrush(QColor(255, 149, 0));
    painter.setCompositionMode(QPainter::CompositionMode_Clear);
    painter.drawEllipse(center, clear, clear);
    painter.setCompositionMode(QPainter::CompositionMode_SourceOver);
    painter.drawEllipse(center, radius, radius);
}
}

namespace viareto {
QString profileIcon(const QString &description)
{
    const auto png = trayPicture(description, 32, true);
    return QStringLiteral("image://viareto-profile/") +
        QString::fromLatin1(png.toBase64(QByteArray::Base64UrlEncoding));
}

QByteArray trayPicture(const QString &description, int side, bool png)
{
    const auto spec = QJsonDocument::fromJson(description.toUtf8()).object();
    QImage image(side, side, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    QPainter painter(&image);
    painter.setRenderHint(QPainter::Antialiasing);
    auto app = icon(spec.value("icon").toString());
    if (app.isNull())
        app = QIcon::fromTheme(QStringLiteral("internet-web-browser"));
    app.paint(&painter, image.rect());
    if (spec.value("badge").isObject())
        badge(painter, side, spec.value("badge").toObject());
    if (spec.value("mark").isObject())
        mark(painter, side, spec.value("mark").toObject());
    painter.end();

    QByteArray bytes;
    if (png) {
        QBuffer buffer(&bytes);
        buffer.open(QIODevice::WriteOnly);
        image.save(&buffer, "PNG");
    } else {
        // StatusNotifierItem specifies straight ARGB in network byte order.
        bytes.reserve(4 * side * side);
        for (int y = 0; y < side; ++y) {
            for (int x = 0; x < side; ++x) {
                const auto color = image.pixelColor(x, y);
                bytes.append(static_cast<char>(color.alpha()));
                bytes.append(static_cast<char>(color.red()));
                bytes.append(static_cast<char>(color.green()));
                bytes.append(static_cast<char>(color.blue()));
            }
        }
    }
    return bytes;
}
}
