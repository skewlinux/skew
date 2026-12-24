#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QDBusVariant>
#include "SkewShellClient.h"
#include "FormaTokens.h"
#include "skew-shell-v1-client-protocol.h"

#include <QGuiApplication>
#include <qpa/qplatformnativeinterface.h>
#include <wayland-client.h>
#include <cstring>

namespace {

QString modeToString(uint32_t mode) {
    switch (mode) {
    case ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_MODERN:
        return QStringLiteral("modern");
    case ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_TILING:
        return QStringLiteral("tiling");
    case ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_CLASSIC:
    default:
        return QStringLiteral("classic");
    }
}

uint32_t modeFromString(const QString& mode) {
    const QString m = mode.toLower();
    if (m == QStringLiteral("modern")) {
        return ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_MODERN;
    }
    if (m == QStringLiteral("tiling")) {
        return ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_TILING;
    }
    return ZSKEW_SHELL_MANAGER_V1_DESKTOP_MODE_CLASSIC;
}

} // namespace

WindowListModel::WindowListModel(QObject* parent) : QAbstractListModel(parent) {}

int WindowListModel::rowCount(const QModelIndex& parent) const {
    if (parent.isValid()) {
        return 0;
    }
    return m_entries.size();
}

QVariant WindowListModel::data(const QModelIndex& index, int role) const {
    if (!index.isValid() || index.row() < 0 || index.row() >= m_entries.size()) {
        return QVariant();
    }
    const auto& e = m_entries[index.row()];
    switch (role) {
    case WindowIdRole:
        return e.id;
    case AppIdRole:
        return e.appId;
    case TitleRole:
        return e.title;
    case WorkspaceRole:
        return e.workspace;
    case FocusedRole:
        return e.focused;
    case FloatingRole:
        return e.floating;
    case MinimizedRole:
        return e.minimized;
    default:
        return QVariant();
    }
}

QHash<int, QByteArray> WindowListModel::roleNames() const {
    return {
        {WindowIdRole, "windowId"},
        {AppIdRole, "appId"},
        {TitleRole, "title"},
        {WorkspaceRole, "workspace"},
        {FocusedRole, "focused"},
        {FloatingRole, "floating"},
        {MinimizedRole, "minimized"},
    };
}

void WindowListModel::replaceAll(const QVector<ShellWindowEntry>& entries) {
    if (m_entries == entries) {
        return;
    }
    beginResetModel();
    m_entries = entries;
    endResetModel();
    emit countChanged();
}

SkewShellClient::SkewShellClient(FormaTokens* tokens, QObject* parent)
    : QObject(parent), m_tokens(tokens) {}

SkewShellClient::~SkewShellClient() {
    if (m_manager) {
        zskew_shell_manager_v1_destroy(m_manager);
        m_manager = nullptr;
    }
    if (m_registry) {
        wl_registry_destroy(m_registry);
        m_registry = nullptr;
    }
}

void SkewShellClient::onRegistryGlobal(
    void* data, wl_registry*, uint32_t name, const char* iface, uint32_t ver) {
    static_cast<SkewShellClient*>(data)->handleRegistryGlobal(name, iface, ver);
}

void SkewShellClient::onRegistryGlobalRemove(void*, wl_registry*, uint32_t) {}

bool SkewShellClient::connectWayland() {
    QPlatformNativeInterface* ni = QGuiApplication::platformNativeInterface();
    if (!ni) {
        return false;
    }
    void* dpy = ni->nativeResourceForIntegration("wl_display");
    if (!dpy) {
        dpy = ni->nativeResourceForIntegration("display");
    }
    if (!dpy) {
        return false;
    }
    m_display = static_cast<wl_display*>(dpy);
    m_registry = wl_display_get_registry(m_display);
    if (!m_registry) {
        return false;
    }
    static const wl_registry_listener listener = {
        &SkewShellClient::onRegistryGlobal,
        &SkewShellClient::onRegistryGlobalRemove,
    };
    wl_registry_add_listener(m_registry, &listener, this);
    wl_display_roundtrip(m_display);
    if (m_manager) {
        wl_display_roundtrip(m_display);
    }
    return m_manager != nullptr;
}

void SkewShellClient::handleRegistryGlobal(uint32_t name, const char* iface, uint32_t version) {
    if (std::strcmp(iface, zskew_shell_manager_v1_interface.name) != 0 || m_manager) {
        return;
    }
    m_manager = static_cast<zskew_shell_manager_v1*>(
        wl_registry_bind(m_registry, name, &zskew_shell_manager_v1_interface, std::min(version, 2u)));
    if (!m_manager) {
        return;
    }
    static const zskew_shell_manager_v1_listener listener = {
        [](void* data, zskew_shell_manager_v1*, uint32_t mode) {
            static_cast<SkewShellClient*>(data)->handleMode(mode);
        },
        [](void* data, zskew_shell_manager_v1*, uint32_t active, uint32_t occupiedMask, uint32_t layout) {
            static_cast<SkewShellClient*>(data)->handleWorkspaceState(active, occupiedMask, layout);
        },
        [](void* data, zskew_shell_manager_v1*, uint32_t id, const char* appId, const char* title, uint32_t ws, uint32_t state) {
            static_cast<SkewShellClient*>(data)->handleWindowInfo(id, appId, title, ws, state);
        },
        [](void* data, zskew_shell_manager_v1*, uint32_t id) {
            static_cast<SkewShellClient*>(data)->handleWindowClosed(id);
        },
        [](void* data, zskew_shell_manager_v1*) {
            static_cast<SkewShellClient*>(data)->handleWindowsDone();
        },
        [](void* data, zskew_shell_manager_v1*, const char* name, uint32_t dark, uint32_t roundnessMilli, const char* motion) {
            static_cast<SkewShellClient*>(data)->handleThemeInfo(name, dark, roundnessMilli, motion);
        },
        [](void* data, zskew_shell_manager_v1*, const char* role, const char* hex) {
            static_cast<SkewShellClient*>(data)->handleThemeColor(role, hex);
        },
        [](void* data, zskew_shell_manager_v1*) {
            static_cast<SkewShellClient*>(data)->handleThemeDone();
        },
        [](void* data, zskew_shell_manager_v1*, uint32_t kind) {
            static_cast<SkewShellClient*>(data)->handleToggleOverlay(kind);
        },
        [](void* data, zskew_shell_manager_v1*, const char* path) {
            static_cast<SkewShellClient*>(data)->handleThemeWallpaper(path);
        },
    };
    zskew_shell_manager_v1_add_listener(m_manager, &listener, this);
    emit connectedChanged();
}

void SkewShellClient::flush() {
    if (m_display) {
        wl_display_flush(m_display);
    }
}

void SkewShellClient::handleMode(uint32_t mode) {
    const QString next = modeToString(mode);
    if (m_mode == next) {
        return;
    }
    m_mode = next;
    emit modeChanged(m_mode);
}

void SkewShellClient::handleWorkspaceState(uint32_t active, uint32_t occupiedMask, uint32_t layout) {
    const QString l = (layout == ZSKEW_SHELL_MANAGER_V1_LAYOUT_KIND_TILING)
                          ? QStringLiteral("tiling")
                          : QStringLiteral("floating");
    m_activeWorkspace = static_cast<int>(active);
    m_occupiedMask = static_cast<int>(occupiedMask);
    m_activeLayout = l;
    emit workspaceChanged();
}

void SkewShellClient::handleWindowInfo(
    uint32_t id, const char* appId, const char* title, uint32_t workspace, uint32_t state) {
    ShellWindowEntry e;
    e.id = id;
    e.appId = QString::fromUtf8(appId ? appId : "");
    e.title = QString::fromUtf8(title ? title : "");
    e.workspace = workspace;
    e.focused = (state & ZSKEW_SHELL_MANAGER_V1_WINDOW_STATE_FOCUSED) != 0;
    e.floating = (state & ZSKEW_SHELL_MANAGER_V1_WINDOW_STATE_FLOATING) != 0;
    e.minimized = (state & ZSKEW_SHELL_MANAGER_V1_WINDOW_STATE_MINIMIZED) != 0;
    m_pendingWindows.insert(id, e);
}

void SkewShellClient::handleWindowClosed(uint32_t id) {
    m_pendingWindows.remove(id);
}

void SkewShellClient::handleWindowsDone() {
    QVector<ShellWindowEntry> list;
    list.reserve(m_pendingWindows.size());
    m_focusedTitle.clear();
    m_focusedAppId.clear();
    QList<uint32_t> keys = m_pendingWindows.keys();
    std::sort(keys.begin(), keys.end());
    for (uint32_t k : keys) {
        const auto& e = m_pendingWindows.value(k);
        if (e.focused) {
            m_focusedTitle = e.title.isEmpty() ? e.appId : e.title;
            m_focusedAppId = e.appId;
        }
        list.append(e);
    }
    m_windows.replaceAll(list);
    emit windowsChanged();
}

void SkewShellClient::handleThemeInfo(
    const char* name, uint32_t dark, uint32_t roundnessMilli, const char* motion) {
    m_pendingThemeName = QString::fromUtf8(name ? name : "Skew");
    m_pendingThemeDark = (dark != 0);
    m_pendingRoundness = roundnessMilli / 1000.0;
    m_pendingMotion = QString::fromUtf8(motion ? motion : "default");
    m_pendingColors.clear();
    m_pendingWallpaper.clear();
}

void SkewShellClient::handleThemeColor(const char* role, const char* hex) {
    if (!role || !hex) {
        return;
    }
    QColor c(QString::fromUtf8(hex));
    if (c.isValid()) {
        m_pendingColors.insert(QString::fromUtf8(role), c);
    }
}

void SkewShellClient::handleThemeWallpaper(const char* path) {
    m_pendingWallpaper = QString::fromUtf8(path ? path : "");
}

void SkewShellClient::handleThemeDone() {
    if (m_tokens) {
        m_tokens->applyRemoteTheme(
            m_pendingThemeName, m_pendingThemeDark, m_pendingRoundness, m_pendingMotion, m_pendingColors);
    }
    // fromLocalFile percent-encodes, so paths with spaces or '#' load correctly.
    const QUrl url = m_pendingWallpaper.isEmpty() ? QUrl() : QUrl::fromLocalFile(m_pendingWallpaper);
    if (url != m_wallpaper) {
        m_wallpaper = url;
        emit wallpaperChanged();
    }
}

void SkewShellClient::handleToggleOverlay(uint32_t kind) {
    if (kind == ZSKEW_SHELL_MANAGER_V1_OVERLAY_KIND_SEARCH) {
        emit toggleSearchRequested();
    } else if (kind == ZSKEW_SHELL_MANAGER_V1_OVERLAY_KIND_SYSTEM_MENU) {
        emit toggleSystemMenuRequested();
    }
}

bool SkewShellClient::isWorkspaceOccupied(int index) const {
    if (index < 1 || index > 31) {
        return false;
    }
    return (m_occupiedMask & (1 << (index - 1))) != 0;
}

void SkewShellClient::setMode(const QString& mode) {
    if (!m_manager) {
        return;
    }
    zskew_shell_manager_v1_set_mode(m_manager, modeFromString(mode));
    flush();
    // The Wayland request switches at once but is not saved: also store the
    // choice through skew-settingsd, so compositor.toml (and with it Skew
    // Control's Desktop page and the next login) follows. The compositor's
    // reload then sees the mode it already has. Fire and forget: without the
    // service the switch still works for this session.
    auto msg = QDBusMessage::createMethodCall(QStringLiteral("org.skewlinux.Settings1"),
                                              QStringLiteral("/org/skewlinux/Settings1"),
                                              QStringLiteral("org.skewlinux.Settings1"), QStringLiteral("Set"));
    msg << QStringLiteral("general.mode") << QVariant::fromValue(QDBusVariant(mode.toLower()));
    QDBusConnection::sessionBus().asyncCall(msg);
}

void SkewShellClient::activateWorkspace(int index) {
    if (!m_manager || index < 1 || index > 10) {
        return;
    }
    zskew_shell_manager_v1_activate_workspace(m_manager, static_cast<uint32_t>(index));
    flush();
}

void SkewShellClient::setLayout(const QString& layout) {
    if (!m_manager) {
        return;
    }
    uint32_t v = ZSKEW_SHELL_MANAGER_V1_LAYOUT_KIND_TOGGLE;
    if (layout == QStringLiteral("floating")) {
        v = ZSKEW_SHELL_MANAGER_V1_LAYOUT_KIND_FLOATING;
    } else if (layout == QStringLiteral("tiling")) {
        v = ZSKEW_SHELL_MANAGER_V1_LAYOUT_KIND_TILING;
    }
    zskew_shell_manager_v1_set_layout(m_manager, v);
    flush();
}

void SkewShellClient::activateWindow(uint32_t id) {
    if (!m_manager || id == 0) {
        return;
    }
    zskew_shell_manager_v1_activate_window(m_manager, id);
    flush();
}

void SkewShellClient::closeWindow(uint32_t id) {
    if (!m_manager || id == 0) {
        return;
    }
    zskew_shell_manager_v1_close_window(m_manager, id);
    flush();
}

void SkewShellClient::spawn(const QString& command) {
    if (!m_manager || command.trimmed().isEmpty()) {
        return;
    }
    const QByteArray utf8 = command.toUtf8();
    zskew_shell_manager_v1_spawn(m_manager, utf8.constData());
    flush();
}

void SkewShellClient::quitSession() {
    if (!m_manager) {
        return;
    }
    zskew_shell_manager_v1_quit_session(m_manager);
    flush();
}
