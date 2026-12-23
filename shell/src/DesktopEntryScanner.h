#pragma once

#include <QString>
#include <QVector>

struct DesktopEntry {
    QString id;
    QString name;
    QString comment;
    QString exec;
    QString iconName;
    QString keywords;
    QString category;
};

QVector<DesktopEntry> scanDesktopEntries();

// Icon= of the desktop file belonging to a window's app_id (empty if none).
// Matches by file id, id ignoring case, StartupWMClass, then the last part of
// a reverse-DNS id; keep in step with compositor/src/icons.rs.
QString desktopIconName(const QString& appId);
