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
