#pragma once

#include <algorithm>
#include <QAbstractTableModel>
#include <QVariant>
#include <QtQml/qqmlregistration.h>

namespace viareto {
// Qt's header and its virtualized table share one model. The shell supplies
// the cells, including their icons and tones. A section has no record key
// and is not selectable. No record is stored beyond the life of the view.
class Records : public QAbstractTableModel
{
    Q_OBJECT
    QML_ELEMENT
public:
    using QAbstractTableModel::QAbstractTableModel;

    int rowCount(const QModelIndex &parent = {}) const override
    {
        return parent.isValid() ? 0 : lines.size();
    }

    int columnCount(const QModelIndex &parent = {}) const override
    {
        return parent.isValid() ? 0 : columns.size();
    }

    QVariant headerData(int section, Qt::Orientation orientation, int role) const override
    {
        if (role != Qt::DisplayRole || orientation != Qt::Horizontal)
            return {};
        return columns.value(section).toMap().value(QStringLiteral("label"));
    }

    QVariant data(const QModelIndex &index, int role) const override
    {
        if (!index.isValid() || role != Qt::DisplayRole)
            return {};
        const auto line = lines.value(index.row()).toMap();
        if (line.contains(QStringLiteral("heading")))
            return index.column() == 0 ? line.value(QStringLiteral("heading")) : QVariant(QString());
        const auto cells = line.value(QStringLiteral("cells")).toList();
        return cells.value(index.column()).toMap().value(QStringLiteral("text"));
    }

    Qt::ItemFlags flags(const QModelIndex &index) const override
    {
        if (!lines.value(index.row()).toMap().contains(QStringLiteral("key")))
            return Qt::NoItemFlags;
        return Qt::ItemIsSelectable | Qt::ItemIsEnabled;
    }

    Q_INVOKABLE void replace(const QVariantList &headers, const QVariantList &rows)
    {
        // A new selection changes no cell. Appending a log entry should
        // leave existing delegates and the reader's scroll position alone.
        if (columns == headers && rows.size() >= lines.size()
            && std::equal(lines.cbegin(), lines.cend(), rows.cbegin())) {
            if (rows.size() == lines.size())
                return;
            beginInsertRows({}, lines.size(), rows.size() - 1);
            lines = rows;
            endInsertRows();
            return;
        }
        beginResetModel();
        columns = headers;
        lines = rows;
        endResetModel();
    }

private:
    QVariantList columns;
    QVariantList lines;
};
}
