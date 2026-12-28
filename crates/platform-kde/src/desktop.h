#pragma once

#include <QString>

namespace viareto {
int runDesktop();
int keyboardModifiers();
void endDesktop();
QString localPath(const QString &url);
}
