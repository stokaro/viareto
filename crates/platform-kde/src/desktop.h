#pragma once

#include <QByteArray>
#include <QString>

namespace viareto {
int runDesktop(bool check);
int keyboardModifiers();
void endDesktop();
QByteArray trayPicture(const QString &description, int side, bool png);
QString localPath(const QString &url);
QString profileIcon(const QString &description);
}
