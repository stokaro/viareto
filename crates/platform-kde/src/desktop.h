#pragma once

#include <QByteArray>
#include <QString>

namespace viareto {
int runDesktop(bool check);
int keyboardModifiers();
bool isX11();
QString xPointer();
bool closeMenu();
quint8 panelModifiers();
void endDesktop();
QByteArray trayPicture(const QString &description, int side, bool png);
QString localPath(const QString &url);
QString profileIcon(const QString &description);
}
