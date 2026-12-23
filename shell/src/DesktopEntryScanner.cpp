#include "DesktopEntryScanner.h"

#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QRegularExpression>
#include <QSet>
#include <QTextStream>
#include <algorithm>

namespace {

QString stripExecFieldCodes(const QString& rawExec)
{
    QString out;
    out.reserve(rawExec.size());

    for (qsizetype i = 0; i < rawExec.size(); ++i) {
        if (rawExec[i] == QLatin1Char('%') && i + 1 < rawExec.size()) {
            const QChar next = rawExec[i + 1];
            if (next == QLatin1Char('%')) {
                out.append(QLatin1Char('%'));
                ++i;
                continue;
            }
            if (QStringView(u"fFuUdDnNickvm").contains(next)) {
                ++i;
                continue;
            }
        }
        out.append(rawExec[i]);
    }

    static const QRegularExpression multiSpace(QStringLiteral("\\s{2,}"));
    return out.replace(multiSpace, QStringLiteral(" ")).trimmed();
}

QString normalizeKeywords(const QString& rawKeywords)
{
    const QStringList parts = rawKeywords.split(QLatin1Char(';'), Qt::SkipEmptyParts);
    QStringList cleaned;
    cleaned.reserve(parts.size());
    for (const QString& part : parts) {
        const QString trimmed = part.trimmed();
        if (!trimmed.isEmpty()) {
            cleaned.append(trimmed);
        }
    }
    return cleaned.join(QLatin1Char(' '));
}

QString primaryCategory(const QString& rawCategories)
{
    const QStringList parts = rawCategories.split(QLatin1Char(';'), Qt::SkipEmptyParts);
    QString fallback;
    for (const QString& part : parts) {
        const QString trimmed = part.trimmed();
        if (trimmed.isEmpty()) {
            continue;
        }
        if (fallback.isEmpty()) {
            fallback = trimmed;
        }
        if (trimmed != QLatin1String("Application")) {
            return trimmed;
        }
    }
    return fallback;
}

QStringList applicationDirectories()
{
    QStringList dirs;

    QString dataHome = qEnvironmentVariable("XDG_DATA_HOME");
    if (dataHome.isEmpty()) {
        dataHome = QDir::homePath() + QStringLiteral("/.local/share");
    }
    dirs.append(QDir::cleanPath(dataHome + QStringLiteral("/applications")));

    QString dataDirs = qEnvironmentVariable("XDG_DATA_DIRS");
    if (dataDirs.isEmpty()) {
        dataDirs = QStringLiteral("/usr/local/share:/usr/share:/var/lib/flatpak/exports/share");
    }
    const QStringList splitDirs = dataDirs.split(QLatin1Char(':'), Qt::SkipEmptyParts);
    for (const QString& dir : splitDirs) {
        const QString appDir = QDir::cleanPath(dir + QStringLiteral("/applications"));
        if (!dirs.contains(appDir)) {
            dirs.append(appDir);
        }
    }

    return dirs;
}

bool parseDesktopFile(const QString& filePath, const QString& id, DesktopEntry& out)
{
    QFile file(filePath);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return false;
    }

    QTextStream stream(&file);
    bool inDesktopEntry = false;
    bool foundDesktopEntry = false;

    QString type;
    QString name;
    QString comment;
    QString genericName;
    QString exec;
    QString icon;
    QString keywords;
    QString categories;
    QString noDisplay;
    QString hidden;

    while (!stream.atEnd()) {
        const QString line = stream.readLine().trimmed();
        if (line.isEmpty() || line.startsWith(QLatin1Char('#'))) {
            continue;
        }

        if (line.startsWith(QLatin1Char('[')) && line.endsWith(QLatin1Char(']'))) {
            if (line == QLatin1String("[Desktop Entry]")) {
                inDesktopEntry = true;
                foundDesktopEntry = true;
            } else if (foundDesktopEntry) {
                break;
            } else {
                inDesktopEntry = false;
            }
            continue;
        }

        if (!inDesktopEntry) {
            continue;
        }

        const qsizetype eqIdx = line.indexOf(QLatin1Char('='));
        if (eqIdx <= 0) {
            continue;
        }

        const QString key = line.left(eqIdx).trimmed();
        const QString val = line.mid(eqIdx + 1).trimmed();

        if (key == QLatin1String("Type")) {
            type = val;
        } else if (key == QLatin1String("Name")) {
            name = val;
        } else if (key == QLatin1String("Comment")) {
            comment = val;
        } else if (key == QLatin1String("GenericName")) {
            genericName = val;
        } else if (key == QLatin1String("Exec")) {
            exec = val;
        } else if (key == QLatin1String("Icon")) {
            icon = val;
        } else if (key == QLatin1String("Keywords")) {
            keywords = val;
        } else if (key == QLatin1String("Categories")) {
            categories = val;
        } else if (key == QLatin1String("NoDisplay")) {
            noDisplay = val;
        } else if (key == QLatin1String("Hidden")) {
            hidden = val;
        }
    }

    if (!foundDesktopEntry || type != QLatin1String("Application")) {
        return false;
    }
    if (noDisplay.compare(QLatin1String("true"), Qt::CaseInsensitive) == 0) {
        return false;
    }
    if (hidden.compare(QLatin1String("true"), Qt::CaseInsensitive) == 0) {
        return false;
    }

    const QString cleanedExec = stripExecFieldCodes(exec);
    if (name.isEmpty() || cleanedExec.isEmpty()) {
        return false;
    }

    out.id = id;
    out.name = name;
    out.comment = comment.isEmpty() ? genericName : comment;
    out.exec = cleanedExec;
    out.iconName = icon;
    out.keywords = normalizeKeywords(keywords);
    out.category = primaryCategory(categories);
    return true;
}

} // namespace

QVector<DesktopEntry> scanDesktopEntries()
{
    QVector<DesktopEntry> entries;
    QSet<QString> seenIds;

    const QStringList appDirs = applicationDirectories();
    for (const QString& appDirPath : appDirs) {
        const QDir appDir(appDirPath);
        if (!appDir.exists()) {
            continue;
        }

        QDirIterator it(
            appDirPath,
            {QStringLiteral("*.desktop")},
            QDir::Files | QDir::Readable,
            QDirIterator::Subdirectories | QDirIterator::FollowSymlinks);

        while (it.hasNext()) {
            const QString filePath = it.next();
            QString id = appDir.relativeFilePath(filePath);
            id.replace(QLatin1Char('/'), QLatin1Char('-'));
            if (id.endsWith(QStringLiteral(".desktop"))) {
                id.chop(8);
            }

            if (id.isEmpty() || seenIds.contains(id)) {
                continue;
            }
            seenIds.insert(id);

            DesktopEntry entry;
            if (parseDesktopFile(filePath, id, entry)) {
                entries.append(std::move(entry));
            }
        }
    }

    std::sort(entries.begin(), entries.end(), [](const DesktopEntry& a, const DesktopEntry& b) {
        const int cmp = QString::compare(a.name, b.name, Qt::CaseInsensitive);
        if (cmp != 0) {
            return cmp < 0;
        }
        return a.id < b.id;
    });

    return entries;
}

QString desktopIconName(const QString& appId)
{
    if (appId.isEmpty()) {
        return {};
    }
    int bestRank = 4;
    QString best;
    QSet<QString> seenIds;
    const QStringList appDirs = applicationDirectories();
    for (const QString& appDirPath : appDirs) {
        const QDir appDir(appDirPath);
        QDirIterator it(
            appDirPath,
            {QStringLiteral("*.desktop")},
            QDir::Files | QDir::Readable,
            QDirIterator::Subdirectories | QDirIterator::FollowSymlinks);
        while (it.hasNext()) {
            const QString filePath = it.next();
            QString id = appDir.relativeFilePath(filePath);
            id.replace(QLatin1Char('/'), QLatin1Char('-'));
            id.chop(8);
            // The first directory with an id shadows the others.
            if (seenIds.contains(id)) {
                continue;
            }
            seenIds.insert(id);

            QFile file(filePath);
            if (!file.open(QIODevice::ReadOnly | QIODevice::Text) || file.size() > 4 * 1024 * 1024) {
                continue;
            }
            QTextStream stream(&file);
            bool inEntry = false;
            QString icon;
            QString wmClass;
            while (!stream.atEnd()) {
                const QString line = stream.readLine().trimmed();
                if (line.startsWith(QLatin1Char('['))) {
                    inEntry = line == QLatin1String("[Desktop Entry]");
                    continue;
                }
                const qsizetype eq = line.indexOf(QLatin1Char('='));
                if (!inEntry || eq <= 0) {
                    continue;
                }
                const QString key = line.left(eq).trimmed();
                if (key == QLatin1String("Icon")) {
                    icon = line.mid(eq + 1).trimmed();
                } else if (key == QLatin1String("StartupWMClass")) {
                    wmClass = line.mid(eq + 1).trimmed();
                }
            }
            if (icon.isEmpty()) {
                continue;
            }
            int rank = 4;
            if (id == appId) {
                rank = 0;
            } else if (id.compare(appId, Qt::CaseInsensitive) == 0) {
                rank = 1;
            } else if (wmClass.compare(appId, Qt::CaseInsensitive) == 0) {
                rank = 2;
            } else if (id.section(QLatin1Char('.'), -1).compare(appId, Qt::CaseInsensitive) == 0) {
                rank = 3;
            }
            if (rank < bestRank) {
                bestRank = rank;
                best = icon;
            }
        }
    }
    return best;
}
