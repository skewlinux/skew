#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QObject>
#include <QUrl>
#include <QString>
#include <QVector>

struct wl_display;
struct wl_registry;
struct zskew_shell_manager_v1;

class FormaTokens;

struct ShellWindowEntry {
    uint32_t id = 0;
    QString appId;
    QString title;
    uint32_t workspace = 1;
    bool focused = false;
    bool floating = false;
    bool minimized = false;

    bool operator==(const ShellWindowEntry& o) const = default;
};

class WindowListModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(int count READ rowCount NOTIFY countChanged)

public:
    enum Roles {
        WindowIdRole = Qt::UserRole + 1,
        AppIdRole,
        TitleRole,
        WorkspaceRole,
        FocusedRole,
        FloatingRole,
        MinimizedRole,
    };

    explicit WindowListModel(QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    const QVector<ShellWindowEntry>& entries() const { return m_entries; }
    void replaceAll(const QVector<ShellWindowEntry>& entries);

signals:
    void countChanged();

private:
    QVector<ShellWindowEntry> m_entries;
};

class SkewShellClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    Q_PROPERTY(QString mode READ mode NOTIFY modeChanged)
    Q_PROPERTY(int activeWorkspace READ activeWorkspace NOTIFY workspaceChanged)
    Q_PROPERTY(int occupiedMask READ occupiedMask NOTIFY workspaceChanged)
    Q_PROPERTY(QString activeLayout READ activeLayout NOTIFY workspaceChanged)
    Q_PROPERTY(QString focusedTitle READ focusedTitle NOTIFY windowsChanged)
    Q_PROPERTY(QString focusedAppId READ focusedAppId NOTIFY windowsChanged)
    Q_PROPERTY(WindowListModel* windows READ windows CONSTANT)
    // file:// URL of the theme's wallpaper; empty when the theme has none.
    Q_PROPERTY(QUrl wallpaper READ wallpaper NOTIFY wallpaperChanged)

public:
    explicit SkewShellClient(FormaTokens* tokens, QObject* parent = nullptr);
    ~SkewShellClient() override;

    bool connectWayland();

    bool connected() const { return m_manager != nullptr; }
    QString mode() const { return m_mode; }
    int activeWorkspace() const { return m_activeWorkspace; }
    int occupiedMask() const { return m_occupiedMask; }
    QString activeLayout() const { return m_activeLayout; }
    QString focusedTitle() const { return m_focusedTitle; }
    QString focusedAppId() const { return m_focusedAppId; }
    WindowListModel* windows() { return &m_windows; }
    QUrl wallpaper() const { return m_wallpaper; }

    Q_INVOKABLE bool isWorkspaceOccupied(int index) const;
    Q_INVOKABLE void setMode(const QString& mode);
    Q_INVOKABLE void activateWorkspace(int index);
    Q_INVOKABLE void setLayout(const QString& layout);
    Q_INVOKABLE void activateWindow(uint32_t id);
    Q_INVOKABLE void closeWindow(uint32_t id);
    Q_INVOKABLE void spawn(const QString& command);
    Q_INVOKABLE void quitSession();

signals:
    void connectedChanged();
    void modeChanged(const QString& mode);
    void workspaceChanged();
    void windowsChanged();
    void toggleSearchRequested();
    void toggleSystemMenuRequested();
    void wallpaperChanged();

private:
    void flush();
    void handleRegistryGlobal(uint32_t name, const char* interface, uint32_t version);
    void handleMode(uint32_t mode);
    void handleWorkspaceState(uint32_t active, uint32_t occupiedMask, uint32_t layout);
    void handleWindowInfo(uint32_t id, const char* appId, const char* title, uint32_t workspace, uint32_t state);
    void handleWindowClosed(uint32_t id);
    void handleWindowsDone();
    void handleThemeInfo(const char* name, uint32_t dark, uint32_t roundnessMilli, const char* motion);
    void handleThemeColor(const char* role, const char* hex);
    void handleThemeDone();
    void handleToggleOverlay(uint32_t kind);
    void handleThemeWallpaper(const char* path);

    static void onRegistryGlobal(void* data, wl_registry* reg, uint32_t name, const char* iface, uint32_t ver);
    static void onRegistryGlobalRemove(void* data, wl_registry* reg, uint32_t name);

    FormaTokens* m_tokens = nullptr;
    wl_display* m_display = nullptr;
    wl_registry* m_registry = nullptr;
    zskew_shell_manager_v1* m_manager = nullptr;

    QString m_mode = QStringLiteral("classic");
    int m_activeWorkspace = 1;
    int m_occupiedMask = 0;
    QString m_activeLayout = QStringLiteral("floating");
    QString m_focusedTitle;
    QString m_focusedAppId;

    WindowListModel m_windows;
    QHash<uint32_t, ShellWindowEntry> m_pendingWindows;

    QString m_pendingThemeName;
    bool m_pendingThemeDark = true;
    double m_pendingRoundness = 1.0;
    QString m_pendingMotion = QStringLiteral("default");
    QHash<QString, QColor> m_pendingColors;
    QString m_pendingWallpaper;
    QUrl m_wallpaper;
};
