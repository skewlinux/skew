#include "DockAppsModel.h"

namespace {

QString normalizeAppId(const QString& appId)
{
    QString lower = appId.trimmed().toLower();
    if (lower.endsWith(QStringLiteral(".desktop"))) {
        lower.chop(8);
    }
    return lower;
}

QString fallbackDisplayName(const QString& appId)
{
    QString base = appId.trimmed();
    if (base.endsWith(QStringLiteral(".desktop"))) {
        base.chop(8);
    }
    const qsizetype dotIdx = base.lastIndexOf(QLatin1Char('.'));
    if (dotIdx >= 0 && dotIdx + 1 < base.size()) {
        base = base.mid(dotIdx + 1);
    }
    if (!base.isEmpty()) {
        base[0] = base[0].toUpper();
    }
    return base;
}

} // namespace

DockAppsModel::DockAppsModel(QObject* parent)
    : QAbstractListModel(parent)
{
    const QVector<DesktopEntry> entries = scanDesktopEntries();
    for (const DesktopEntry& entry : entries) {
        m_desktopLookup.insert(normalizeAppId(entry.id), entry);
    }
    rebuildItems();
}

int DockAppsModel::rowCount(const QModelIndex& parent) const
{
    if (parent.isValid()) {
        return 0;
    }
    return static_cast<int>(m_items.size());
}

QVariant DockAppsModel::data(const QModelIndex& index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= m_items.size()) {
        return {};
    }

    const DockItem& item = m_items.at(index.row());
    switch (role) {
    case AppIdRole:
        return item.appId;
    case NameRole:
        return item.name;
    case ExecRole:
        return item.exec;
    case RunningRole:
        return item.running;
    case FocusedRole:
        return item.focused;
    case WindowCountRole:
        return item.windowCount;
    case FirstWindowIdRole:
        return item.firstWindowId;
    case IsSettingsRole:
        return item.isSettings;
    case MinimizedRole:
        // Every window of the app is hidden.
        return item.running && item.minimizedCount == item.windowCount;
    default:
        return {};
    }
}

QHash<int, QByteArray> DockAppsModel::roleNames() const
{
    return {
        {AppIdRole, "appId"},
        {NameRole, "name"},
        {ExecRole, "exec"},
        {RunningRole, "running"},
        {FocusedRole, "focused"},
        {WindowCountRole, "windowCount"},
        {FirstWindowIdRole, "firstWindowId"},
        {IsSettingsRole, "isSettings"},
        {MinimizedRole, "minimized"},
    };
}

int DockAppsModel::count() const
{
    return static_cast<int>(m_items.size());
}

void DockAppsModel::updateWindows(const QVector<DockWindowEntry>& windows)
{
    m_windows = windows;
    rebuildItems();
}

void DockAppsModel::trigger(int row)
{
    if (row < 0 || row >= m_items.size()) {
        return;
    }

    const DockItem& item = m_items.at(row);
    if (item.running) {
        emit activateWindowRequested(item.minimizedWindowId != 0 ? item.minimizedWindowId : item.firstWindowId);
    } else if (item.isSettings) {
        emit openSettingsRequested();
    } else if (!item.exec.isEmpty()) {
        emit spawnRequested(item.exec);
    }
}

void DockAppsModel::rebuildItems()
{
    const int oldCount = static_cast<int>(m_items.size());

    struct FavoriteSpec {
        QString appId;
        QString name;
        QString exec;
        bool isSettings;
    };

    const QVector<FavoriteSpec> favorites = {
        {QStringLiteral("foot"), QStringLiteral("Terminal"), QStringLiteral("foot"), false},
        {QStringLiteral("chromium"), QStringLiteral("Browser"), QStringLiteral("chromium"), false},
        {QStringLiteral("org.skewlinux.Control"), QStringLiteral("Settings"), QStringLiteral("skew-control"), true},
    };

    QVector<DockItem> nextItems;
    nextItems.reserve(favorites.size() + m_windows.size());
    QHash<QString, qsizetype> indexByNormId;

    for (const FavoriteSpec& fav : favorites) {
        const qsizetype idx = nextItems.size();
        indexByNormId.insert(normalizeAppId(fav.appId), idx);
        nextItems.append({
            fav.appId,
            fav.name,
            fav.exec,
            false,
            false,
            0,
            0,
            fav.isSettings,
        });
    }

    for (const DockWindowEntry& win : m_windows) {
        const QString rawAppId = win.appId.trimmed().isEmpty() ? win.title.trimmed() : win.appId.trimmed();
        if (rawAppId.isEmpty()) {
            continue;
        }

        const QString normId = normalizeAppId(rawAppId);
        auto it = indexByNormId.constFind(normId);
        if (it == indexByNormId.constEnd()) {
            const DesktopEntry entry = m_desktopLookup.value(normId);
            const QString name = entry.name.isEmpty() ? fallbackDisplayName(rawAppId) : entry.name;
            const QString exec = entry.exec.isEmpty() ? rawAppId : entry.exec;
            const qsizetype idx = nextItems.size();
            indexByNormId.insert(normId, idx);
            nextItems.append({
                rawAppId,
                name,
                exec,
                true,
                win.focused,
                1,
                win.id,
                false,
                win.minimized ? win.id : 0,
                win.minimized ? 1 : 0,
            });
        } else {
            DockItem& item = nextItems[it.value()];
            if (!item.running) {
                item.running = true;
                item.firstWindowId = win.id;
            }
            item.windowCount += 1;
            if (win.minimized) {
                item.minimizedCount += 1;
                if (item.minimizedWindowId == 0) {
                    item.minimizedWindowId = win.id;
                }
            }
            if (win.focused) {
                item.focused = true;
            }
        }
    }

    beginResetModel();
    m_items = std::move(nextItems);
    endResetModel();

    if (oldCount != m_items.size()) {
        emit countChanged();
    }
}
