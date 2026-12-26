#include "WinBoatApps.h"

#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>

QStringList winBoatAppNames(const QString& usagePath)
{
    constexpr qint64 limit = 1024 * 1024;
    QFile file(usagePath);
    if (!QFileInfo(file).isFile() || !file.open(QIODevice::ReadOnly)) {
        return {};
    }
    const QByteArray bytes = file.read(limit + 1);
    if (bytes.size() > limit) {
        return {};
    }
    const auto usage = QJsonDocument::fromJson(bytes).object();
    QStringList names;
    for (auto it = usage.begin(); it != usage.end() && names.size() < 512; ++it) {
        const QString name = it.key().simplified();
        if (!name.isEmpty() && name.size() <= 128 && it.value().toInteger(-1) >= 0) {
            names.append(name);
        }
    }
    names.removeDuplicates();
    return names;
}
