#include "SearchModel.h"

#include "DesktopEntryScanner.h"
#include "SessionActions.h"

#include "WinBoatApps.h"

#include <QDir>
#include <QFileInfo>
#include <QRegularExpression>
#include <algorithm>

namespace {

constexpr int EMPTY_QUERY_APP_LIMIT = 16;

QString appGlyphForName(const QString& name)
{
    for (const QChar ch : name) {
        if (ch.isLetterOrNumber()) {
            return QString(ch.toUpper());
        }
    }
    return QStringLiteral("▸");
}

} // namespace

SearchModel::SearchModel(SessionActions* sessionActions, QObject* parent)
    : QAbstractListModel(parent)
    , m_sessionActions(sessionActions)
{
    reload();
}

int SearchModel::rowCount(const QModelIndex& parent) const
{
    if (parent.isValid()) {
        return 0;
    }
    return static_cast<int>(m_filtered.size());
}

QVariant SearchModel::data(const QModelIndex& index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= m_filtered.size()) {
        return {};
    }

    const Entry& item = m_filtered.at(index.row());
    switch (role) {
    case IdRole:
        return item.id;
    case NameRole:
        return item.name;
    case SubtitleRole:
        return item.subtitle;
    case CategoryRole:
        return item.category;
    case BadgeRole:
        return item.badge;
    case GlyphRole:
        return item.glyph;
    case ActionIdRole:
        return item.actionId;
    case ItemIdRole:
        return item.id;
    default:
        return {};
    }
}

QHash<int, QByteArray> SearchModel::roleNames() const
{
    return {
        {IdRole, "id"},
        {NameRole, "name"},
        {SubtitleRole, "subtitle"},
        {CategoryRole, "category"},
        {BadgeRole, "badge"},
        {GlyphRole, "glyph"},
        {ActionIdRole, "actionId"},
        {ItemIdRole, "itemId"},
    };
}

QString SearchModel::query() const
{
    return m_query;
}

void SearchModel::setQuery(const QString& query)
{
    if (m_query == query) {
        return;
    }
    m_query = query;
    emit queryChanged();
    updateFilter();
}

QString SearchModel::categoryFilter() const
{
    return m_categoryFilter;
}

void SearchModel::setCategoryFilter(const QString& categoryFilter)
{
    const QString normalized = categoryFilter.isEmpty() ? QStringLiteral("all") : categoryFilter;
    if (m_categoryFilter == normalized) {
        return;
    }
    m_categoryFilter = normalized;
    emit categoryFilterChanged();
    updateFilter();
}

int SearchModel::selectedIndex() const
{
    return m_selectedIndex;
}

void SearchModel::setSelectedIndex(int selectedIndex)
{
    int clamped = -1;
    if (!m_filtered.isEmpty()) {
        clamped = std::clamp(selectedIndex, 0, static_cast<int>(m_filtered.size()) - 1);
    }
    if (m_selectedIndex == clamped) {
        return;
    }
    m_selectedIndex = clamped;
    emit selectedIndexChanged();
}

int SearchModel::count() const
{
    return static_cast<int>(m_filtered.size());
}

void SearchModel::reload()
{
    rebuildAllEntries();
    updateFilter();
}

bool SearchModel::activate(int row)
{
    if (row < 0 || row >= m_filtered.size()) {
        return false;
    }

    const Entry item = m_filtered.at(row);
    const QString& action = item.actionId;

    if (action.startsWith(QLatin1String("mode:"))) {
        emit modeRequested(action.mid(5));
        return true;
    }

    if (action == QLatin1String("action:gaming-mode")) {
        if (!m_sessionActions) {
            return true;
        }
        m_sessionActions->clearStatus();
        m_sessionActions->switchToGamingMode();
        return m_sessionActions->statusMessage().isEmpty();
    }

    if (action.startsWith(QLatin1String("install:"))) {
        if (!m_sessionActions) {
            return true;
        }
        m_sessionActions->clearStatus();
        m_sessionActions->installExtra(action.mid(8));
        return m_sessionActions->statusMessage().isEmpty();
    }

    if (action.startsWith(QLatin1String("settings:"))) {
        if (!m_sessionActions) {
            return true;
        }
        m_sessionActions->clearStatus();
        m_sessionActions->openSettings(action.mid(9));
        return m_sessionActions->statusMessage().isEmpty();
    }

    if (action.startsWith(QLatin1String("power:"))) {
        if (!m_sessionActions) {
            return true;
        }
        m_sessionActions->clearStatus();
        const QString kind = action.mid(6);
        if (kind == QLatin1String("lock")) {
            m_sessionActions->lockSession();
        } else if (kind == QLatin1String("logout")) {
            m_sessionActions->logOut();
        } else if (kind == QLatin1String("suspend")) {
            m_sessionActions->suspend();
        } else if (kind == QLatin1String("reboot")) {
            m_sessionActions->reboot();
        } else if (kind == QLatin1String("poweroff")) {
            m_sessionActions->powerOff();
        }
        return m_sessionActions->statusMessage().isEmpty();
    }

    if (!item.exec.isEmpty()) {
        emit spawnRequested(item.exec);
        return true;
    }

    return false;
}

void SearchModel::moveSelection(int delta)
{
    if (m_filtered.isEmpty()) {
        setSelectedIndex(-1);
        return;
    }

    const int n = static_cast<int>(m_filtered.size());
    if (m_selectedIndex < 0) {
        setSelectedIndex(delta >= 0 ? 0 : n - 1);
        return;
    }

    int next = (m_selectedIndex + delta) % n;
    if (next < 0) {
        next += n;
    }
    setSelectedIndex(next);
}

void SearchModel::rebuildAllEntries()
{
    m_allEntries.clear();

    // Modes
    m_allEntries.append({
        QStringLiteral("mode:classic"),
        QStringLiteral("Classic Mode"),
        QStringLiteral("Familiar desktop panel, floating windows, and taskbar"),
        QStringLiteral("modes"),
        QStringLiteral("Mode"),
        QStringLiteral("⊞"),
        QStringLiteral("mode:classic"),
        QStringLiteral("desktop layout floating taskbar classic"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("mode:modern"),
        QStringLiteral("Modern Mode"),
        QStringLiteral("Adaptive hybrid workspace with floating dock and top bar"),
        QStringLiteral("modes"),
        QStringLiteral("Mode"),
        QStringLiteral("◈"),
        QStringLiteral("mode:modern"),
        QStringLiteral("desktop layout adaptive dock modern"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("mode:tiling"),
        QStringLiteral("Tiling Mode"),
        QStringLiteral("Keyboard-driven automatic tiling layout"),
        QStringLiteral("modes"),
        QStringLiteral("Mode"),
        QStringLiteral("▦"),
        QStringLiteral("mode:tiling"),
        QStringLiteral("desktop layout keyboard bspwm hyprland tiling"),
        QString(),
        true,
    });

    // Gaming Mode
    m_allEntries.append({
        QStringLiteral("action:gaming-mode"),
        QStringLiteral("Switch to Gaming Mode"),
        QStringLiteral("Switch session to Skew Play (Steam / gamescope)"),
        QStringLiteral("modes"),
        QStringLiteral("Gaming"),
        QStringLiteral("▶"),
        QStringLiteral("action:gaming-mode"),
        QStringLiteral("steam gamescope play gamepad gaming"),
        QString(),
        true,
    });

    // Install: optional software (skew-get) and the Packages app.
    m_allEntries.append({
        QStringLiteral("install:winboat"),
        QStringLiteral("Windows Apps (WinBoat)"),
        QStringLiteral("Run Windows apps in their own windows; installs WinBoat with Docker"),
        QStringLiteral("install"),
        QStringLiteral("Install"),
        QStringLiteral("▣"),
        QStringLiteral("install:winboat"),
        QStringLiteral("install windows win exe office bridge winboat docker"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("install:packages"),
        QStringLiteral("Packages"),
        QStringLiteral("Find, install and remove Debian packages"),
        QStringLiteral("install"),
        QStringLiteral("Install"),
        QStringLiteral("▤"),
        QStringLiteral("install:packages"),
        QStringLiteral("apt deb debian package manager software install remove"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("install:store"),
        QStringLiteral("App Store (Bazaar)"),
        QStringLiteral("Apps from Flathub; installs Flatpak and Bazaar on first use"),
        QStringLiteral("install"),
        QStringLiteral("Install"),
        QStringLiteral("◫"),
        QStringLiteral("install:store"),
        QStringLiteral("install store flathub flatpak apps software bazaar"),
        QString(),
        true,
    });

    // Settings: one entry per Skew Control page that exists (Displays is added
    // with its page, not before).
    m_allEntries.append({
        QStringLiteral("settings:general"),
        QStringLiteral("Skew Control — Settings"),
        QStringLiteral("Configure Skew Desktop and preferences"),
        QStringLiteral("settings"),
        QStringLiteral("Settings"),
        QStringLiteral("⚙"),
        QStringLiteral("settings:general"),
        QStringLiteral("preferences control center config"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("settings:appearance"),
        QStringLiteral("Appearance & Theme"),
        QStringLiteral("Colours, Forma tokens, wallpaper, and motion"),
        QStringLiteral("settings"),
        QStringLiteral("Settings"),
        QStringLiteral("◐"),
        QStringLiteral("settings:appearance"),
        QStringLiteral("theme forma accent dark light wallpaper"),
        QString(),
        true,
    });

    m_allEntries.append({
        QStringLiteral("settings:keyboard"),
        QStringLiteral("Keyboard & Shortcuts"),
        QStringLiteral("Shortcut preset, keyboard layout and key repeat"),
        QStringLiteral("settings"),
        QStringLiteral("Settings"),
        QStringLiteral("⌨"),
        QStringLiteral("settings:keyboard"),
        QStringLiteral("keybindings shortcuts hotkeys omarchy hyprland layout repeat"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("settings:desktop"),
        QStringLiteral("Desktop Mode & Layout"),
        QStringLiteral("Classic, Modern or Tiling; gaps, borders and default apps"),
        QStringLiteral("settings"),
        QStringLiteral("Settings"),
        QStringLiteral("▦"),
        QStringLiteral("settings:desktop"),
        QStringLiteral("mode classic modern tiling gaps border terminal browser"),
        QString(),
        true,
    });

    // Power
    m_allEntries.append({
        QStringLiteral("power:lock"),
        QStringLiteral("Lock Session"),
        QStringLiteral("Lock the current desktop session"),
        QStringLiteral("power"),
        QStringLiteral("Power"),
        QStringLiteral("🔒"),
        QStringLiteral("power:lock"),
        QStringLiteral("screen lock security"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("power:logout"),
        QStringLiteral("Log Out"),
        QStringLiteral("End the current Wayland session"),
        QStringLiteral("power"),
        QStringLiteral("Power"),
        QStringLiteral("↪"),
        QStringLiteral("power:logout"),
        QStringLiteral("sign out exit session quit"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("power:suspend"),
        QStringLiteral("Suspend"),
        QStringLiteral("Put the system to sleep"),
        QStringLiteral("power"),
        QStringLiteral("Power"),
        QStringLiteral("☾"),
        QStringLiteral("power:suspend"),
        QStringLiteral("sleep standby"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("power:reboot"),
        QStringLiteral("Reboot"),
        QStringLiteral("Restart the computer"),
        QStringLiteral("power"),
        QStringLiteral("Power"),
        QStringLiteral("↻"),
        QStringLiteral("power:reboot"),
        QStringLiteral("restart"),
        QString(),
        true,
    });
    m_allEntries.append({
        QStringLiteral("power:poweroff"),
        QStringLiteral("Power Off"),
        QStringLiteral("Shut down the computer"),
        QStringLiteral("power"),
        QStringLiteral("Power"),
        QStringLiteral("⏻"),
        QStringLiteral("power:poweroff"),
        QStringLiteral("shutdown halt turn off"),
        QString(),
        true,
    });

    // Scanned .desktop applications
    const QVector<DesktopEntry> apps = scanDesktopEntries();
    for (const DesktopEntry& app : apps) {
        QString keywords = app.keywords;
        if (!app.category.isEmpty()) {
            if (!keywords.isEmpty()) {
                keywords += QLatin1Char(' ');
            }
            keywords += app.category;
        }
        m_allEntries.append({
            app.id,
            app.name,
            app.comment.isEmpty() ? app.exec : app.comment,
            QStringLiteral("apps"),
            QStringLiteral("App"),
            appGlyphForName(app.name),
            QStringLiteral("app:") + app.id,
            keywords,
            app.exec,
            false,
        });
    }

    // Show known Windows apps without treating cache contents as commands.
    const QString winboat = QStringLiteral("/opt/winboat/winboat");
    if (QFileInfo(winboat).isExecutable()) {
        const auto names = winBoatAppNames(QDir::home().filePath(QStringLiteral(".winboat/appUsage.json")));
        for (const QString& name : names) {
            m_allEntries.append({
                QStringLiteral("winboat:") + name,
                name,
                QStringLiteral("Open WinBoat and select this Windows app"),
                QStringLiteral("apps"),
                QStringLiteral("Windows"),
                appGlyphForName(name),
                QStringLiteral("app:winboat:") + name,
                QStringLiteral("windows winboat bridge"),
                winboat,
                false,
            });
        }
    }
}

void SearchModel::updateFilter()
{
    const int oldCount = static_cast<int>(m_filtered.size());
    const QString trimmedQuery = m_query.trimmed();
    const QString lowerQuery = trimmedQuery.toLower();

    struct ScoredEntry {
        Entry entry;
        int score;
        int order;
    };

    QVector<ScoredEntry> results;
    results.reserve(m_allEntries.size());

    if (lowerQuery.isEmpty()) {
        int appCount = 0;
        for (int i = 0; i < m_allEntries.size(); ++i) {
            const Entry& entry = m_allEntries.at(i);
            if (m_categoryFilter == QLatin1String("all")) {
                if (entry.category == QLatin1String("modes")) {
                    results.append({entry, 0, i});
                } else if (entry.category == QLatin1String("apps") && appCount < EMPTY_QUERY_APP_LIMIT) {
                    results.append({entry, 0, i});
                    ++appCount;
                }
            } else if (entry.category == m_categoryFilter) {
                results.append({entry, 0, i});
            }
        }
    } else {
        for (int i = 0; i < m_allEntries.size(); ++i) {
            const Entry& entry = m_allEntries.at(i);
            if (m_categoryFilter != QLatin1String("all") && entry.category != m_categoryFilter) {
                continue;
            }
            const int score = scoreEntry(entry, lowerQuery);
            if (score > 0) {
                results.append({entry, score, i});
            }
        }

        std::stable_sort(results.begin(), results.end(), [](const ScoredEntry& a, const ScoredEntry& b) {
            if (a.score != b.score) {
                return a.score > b.score;
            }
            return a.order < b.order;
        });
    }

    beginResetModel();
    m_filtered.clear();
    m_filtered.reserve(results.size());
    for (ScoredEntry& item : results) {
        m_filtered.append(std::move(item.entry));
    }
    endResetModel();

    if (oldCount != m_filtered.size()) {
        emit countChanged();
    }

    const int newSelected = m_filtered.isEmpty() ? -1 : 0;
    if (m_selectedIndex != newSelected) {
        m_selectedIndex = newSelected;
        emit selectedIndexChanged();
    }
}

int SearchModel::scoreEntry(const Entry& entry, const QString& lowerQuery) const
{
    const QString lowerName = entry.name.toLower();
    if (lowerName == lowerQuery || lowerName.startsWith(lowerQuery)) {
        return 300;
    }

    static const QRegularExpression wordSplit(QStringLiteral("[\\s\\-_/\\.:—]+"));
    const QStringList words = lowerName.split(wordSplit, Qt::SkipEmptyParts);
    for (const QString& word : words) {
        if (word.startsWith(lowerQuery)) {
            return 200;
        }
    }

    if (lowerName.contains(lowerQuery)) {
        return 120;
    }

    if (entry.keywords.toLower().contains(lowerQuery)
        || entry.subtitle.toLower().contains(lowerQuery)
        || entry.id.toLower().contains(lowerQuery)) {
        return 60;
    }

    return 0;
}
