#include "AppIconProvider.h"
#include "FormaSpring.h"
#include "FormaTokens.h"
#include "LayerWindow.h"
#include "NotificationServer.h"
#ifdef SKEW_HAVE_POLKIT
#include "PolkitAgent.h"
#endif
#include "SearchModel.h"
#include "SessionActions.h"
#include "DockAppsModel.h"
#include "SkewShellClient.h"
#include "SkewSvgProvider.h"

#include <QCommandLineOption>
#include <QCommandLineParser>
#include <QGuiApplication>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QRegion>
#include <QTimer>
#include <QDebug>
#include <QFile>
#include <QRegularExpression>

#include <cstring>
#include <filesystem>
#include <memory>

class ShellOrchestrator : public QObject {
    Q_OBJECT

public:
    ShellOrchestrator(
        QQmlApplicationEngine* engine,
        FormaTokens* tokens,
        SkewShellClient* client,
        SessionActions* actions,
        SearchModel* search,
        DockAppsModel* dock,
        NotificationServer* notifications,
        QObject* parent = nullptr)
        : QObject(parent),
          m_engine(engine),
          m_tokens(tokens),
          m_client(client),
          m_actions(actions),
          m_search(search),
          m_dock(dock),
          m_notifications(notifications) {
        connect(m_notifications, &NotificationServer::countChanged, this, &ShellOrchestrator::syncNotifications);
        connect(m_client, &SkewShellClient::modeChanged, this, &ShellOrchestrator::applyMode);
        connect(m_client, &SkewShellClient::windowsChanged, this, &ShellOrchestrator::syncDock);
        connect(m_client, &SkewShellClient::toggleSearchRequested, this, &ShellOrchestrator::toggleSearch);
        connect(m_client, &SkewShellClient::toggleSystemMenuRequested, this, &ShellOrchestrator::toggleSystemMenu);

        connect(m_actions, &SessionActions::spawnRequested, m_client, &SkewShellClient::spawn);
        connect(m_actions, &SessionActions::quitSessionRequested, m_client, &SkewShellClient::quitSession);

        connect(m_search, &SearchModel::spawnRequested, m_client, &SkewShellClient::spawn);
        connect(m_search, &SearchModel::modeRequested, m_client, &SkewShellClient::setMode);

        connect(m_dock, &DockAppsModel::spawnRequested, m_client, &SkewShellClient::spawn);
        connect(m_dock, &DockAppsModel::activateWindowRequested, m_client, &SkewShellClient::activateWindow);
        connect(m_dock, &DockAppsModel::openSettingsRequested, this, [this]() {
            m_actions->openSettings(QStringLiteral("general"));
        });
    }

    ~ShellOrchestrator() override {
        clearChrome();
        m_systemMenu.reset();
        m_searchOverlay.reset();
        m_notificationWindow.reset();
#ifdef SKEW_HAVE_POLKIT
        m_polkitWindow.reset();
#endif
        m_wallpaper.reset();
    }

#ifdef SKEW_HAVE_POLKIT
    // The polkit agent's password dialog. Its window exists only while a
    // request is active, and it takes the keyboard exclusively while it does.
    void setPolkitAgent(PolkitAgent* agent) {
        m_polkit = agent;
        if (m_polkit) {
            connect(m_polkit, &PolkitAgent::stateChanged, this, &ShellOrchestrator::syncPolkit);
        }
    }
#endif

    void start(bool openSystemMenuOnStart, bool openSearchOnStart) {
        // Wallpaper: full-output background layer. Exclusive zone -1 keeps it
        // under panels instead of being pushed aside by their reserved areas.
        m_wallpaper = makeWindow(
            QUrl(QStringLiteral("qrc:/qml/shell/Wallpaper.qml")),
            LayerWindow::Background,
            LayerWindow::AnchorTop | LayerWindow::AnchorBottom | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
            -1,
            QMargins(),
            LayerWindow::KeyboardNone,
            QStringLiteral("skew-wallpaper"),
            QSize(0, 0));
        if (m_wallpaper) {
            m_wallpaper->present();
        }
        syncDock();
        applyMode(m_client->mode());
        if (openSystemMenuOnStart) {
            QTimer::singleShot(150, this, &ShellOrchestrator::openSystemMenu);
        } else if (openSearchOnStart) {
            QTimer::singleShot(150, this, &ShellOrchestrator::openSearch);
        }
    }

    Q_INVOKABLE void openSystemMenu() {
        if (m_searchOpen) {
            closeSearch();
        }
        m_systemMenu = makeWindow(
            QUrl(QStringLiteral("qrc:/qml/shell/SystemMenu.qml")),
            LayerWindow::Overlay,
            LayerWindow::AnchorTop | LayerWindow::AnchorBottom | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
            -1,
            QMargins(0, 0, 0, 0),
            LayerWindow::KeyboardExclusive,
            QStringLiteral("skew-system-menu"),
            QSize(0, 0));
        if (m_systemMenu) {
            m_systemMenu->present();
            m_systemMenuOpen = true;
            if (auto* root = m_systemMenu->rootObject()) {
                QMetaObject::invokeMethod(root, "prepareOpen");
            }
        }
    }

    Q_INVOKABLE void closeSystemMenu() {
        if (m_systemMenu && m_systemMenuOpen) {
            m_systemMenu->dismiss();
            if (auto* raw = m_systemMenu.release()) {
                raw->deleteLater();
            }
            m_systemMenuOpen = false;
        }
    }

    Q_INVOKABLE void toggleSystemMenu() {
        if (m_systemMenuOpen) {
            closeSystemMenu();
        } else {
            openSystemMenu();
        }
    }

    Q_INVOKABLE void openSearch() {
        if (m_systemMenuOpen) {
            closeSystemMenu();
        }
        m_searchOverlay = makeWindow(
            QUrl(QStringLiteral("qrc:/qml/shell/SearchOverlay.qml")),
            LayerWindow::Overlay,
            LayerWindow::AnchorTop | LayerWindow::AnchorBottom | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
            -1,
            QMargins(0, 0, 0, 0),
            LayerWindow::KeyboardExclusive,
            QStringLiteral("skew-search"),
            QSize(0, 0));
        if (m_searchOverlay) {
            m_searchOverlay->present();
            m_searchOpen = true;
            if (auto* root = m_searchOverlay->rootObject()) {
                QMetaObject::invokeMethod(root, "prepareOpen");
            }
        }
    }

    Q_INVOKABLE void closeSearch() {
        if (m_searchOverlay && m_searchOpen) {
            m_searchOverlay->dismiss();
            if (auto* raw = m_searchOverlay.release()) {
                raw->deleteLater();
            }
            m_searchOpen = false;
        }
    }

    Q_INVOKABLE void toggleSearch() {
        if (m_searchOpen) {
            closeSearch();
        } else {
            openSearch();
        }
    }

    // Only the notification cards take pointer input; the rest of the column
    // (which spans the output's height) stays click-through via the mask,
    // which Qt's Wayland backend sends as the surface's input region.
    Q_INVOKABLE void setNotificationInputHeight(int height) {
        m_notificationInputHeight = height;
        if (m_notificationWindow) {
            m_notificationWindow->setMask(QRegion(0, 0, m_notificationWindow->width(), height));
        }
    }

private:
#ifdef SKEW_HAVE_POLKIT
    void syncPolkit() {
        if (!m_polkit) {
            return;
        }
        if (m_polkit->active() && !m_polkitWindow) {
            m_polkitWindow = makeWindow(
                QUrl(QStringLiteral("qrc:/qml/shell/PolkitDialog.qml")),
                LayerWindow::Overlay,
                LayerWindow::AnchorTop | LayerWindow::AnchorBottom | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
                -1,
                QMargins(),
                LayerWindow::KeyboardExclusive,
                QStringLiteral("skew-polkit"),
                QSize(0, 0));
            if (m_polkitWindow) {
                m_polkitWindow->present();
            } else {
                // Without a dialog nobody can answer; refuse the request now
                // instead of leaving polkit waiting.
                qWarning() << "skew-shell: polkit dialog failed to load; refusing the request";
                m_polkit->cancel();
            }
        } else if (!m_polkit->active() && m_polkitWindow) {
            m_polkitWindow->dismiss();
            if (auto* raw = m_polkitWindow.release()) {
                raw->deleteLater();
            }
        }
    }
#endif

    // The popup surface exists only while there is something to show.
    void syncNotifications() {
        if (m_notifications->count() > 0 && !m_notificationWindow) {
            m_notificationWindow = makeWindow(
                QUrl(QStringLiteral("qrc:/qml/shell/NotificationPopups.qml")),
                LayerWindow::Overlay,
                LayerWindow::AnchorTop | LayerWindow::AnchorBottom | LayerWindow::AnchorRight,
                0,  // respects the bars' exclusive zones
                QMargins(),
                LayerWindow::KeyboardNone,
                QStringLiteral("skew-notifications"),
                QSize(400, 0));
            if (m_notificationWindow) {
                m_notificationWindow->setMask(QRegion(0, 0, 400, m_notificationInputHeight));
                m_notificationWindow->present();
            }
        } else if (m_notifications->count() == 0 && m_notificationWindow) {
            m_notificationWindow->dismiss();
            if (auto* raw = m_notificationWindow.release()) {
                raw->deleteLater();
            }
        }
    }

    std::unique_ptr<LayerWindow> makeWindow(
        const QUrl& url,
        LayerWindow::Layer layer,
        LayerWindow::Anchors anchors,
        int exclusiveZone,
        const QMargins& margins,
        LayerWindow::KeyboardMode kb,
        const QString& scope,
        const QSize& desiredSize) {
        auto win = std::make_unique<LayerWindow>(m_engine);
        win->setSource(url);
        if (win->status() == QQuickView::Error) {
            for (const auto& err : win->errors()) {
                qWarning() << "skew-shell QML error in" << url << ":" << err.toString();
            }
            return nullptr;
        }
        win->configureLayer(layer, anchors, exclusiveZone, margins, kb, scope, desiredSize);
        return win;
    }

    void clearChrome() {
        for (auto& w : m_chrome) {
            if (w) {
                w->dismiss();
            }
        }
        m_chrome.clear();
    }

    void applyMode(const QString& mode) {
        const QString m = mode.toLower();
        const bool isTiling = (m == QStringLiteral("tiling"));
        m_tokens->setCompact(isTiling);
        if (m == m_activeMode && !m_chrome.empty()) {
            return;
        }
        m_activeMode = m;
        clearChrome();

        if (m == QStringLiteral("modern")) {
            if (auto topBar = makeWindow(
                    QUrl(QStringLiteral("qrc:/qml/shell/ModernTopBar.qml")),
                    LayerWindow::Top,
                    LayerWindow::AnchorTop | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
                    42,
                    QMargins(8, 6, 8, 0),
                    LayerWindow::KeyboardNone,
                    QStringLiteral("skew-bar"),
                    QSize(0, 36))) {
                topBar->present();
                m_chrome.push_back(std::move(topBar));
            }
            if (auto dock = makeWindow(
                    QUrl(QStringLiteral("qrc:/qml/shell/ModernDock.qml")),
                    LayerWindow::Top,
                    LayerWindow::AnchorBottom,
                    68,
                    QMargins(0, 0, 0, 8),
                    LayerWindow::KeyboardNone,
                    QStringLiteral("skew-dock"),
                    QSize(460, 60))) {
                dock->present();
                m_chrome.push_back(std::move(dock));
            }
        } else if (m == QStringLiteral("tiling")) {
            if (auto bar = makeWindow(
                    QUrl(QStringLiteral("qrc:/qml/shell/TilingBar.qml")),
                    LayerWindow::Top,
                    LayerWindow::AnchorTop | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
                    36,
                    QMargins(8, 6, 8, 0),
                    LayerWindow::KeyboardNone,
                    QStringLiteral("skew-bar"),
                    QSize(0, 30))) {
                bar->present();
                m_chrome.push_back(std::move(bar));
            }
        } else {
            // Classic mode (default): floating bottom taskbar.
            if (auto panel = makeWindow(
                    QUrl(QStringLiteral("qrc:/qml/shell/ClassicPanel.qml")),
                    LayerWindow::Top,
                    LayerWindow::AnchorBottom | LayerWindow::AnchorLeft | LayerWindow::AnchorRight,
                    56,
                    QMargins(8, 0, 8, 8),
                    LayerWindow::KeyboardNone,
                    QStringLiteral("skew-panel"),
                    QSize(0, 48))) {
                panel->present();
                m_chrome.push_back(std::move(panel));
            }
        }
    }

    void syncDock() {
        QVector<DockWindowEntry> list;
        const auto& wins = m_client->windows()->entries();
        list.reserve(wins.size());
        for (const auto& w : wins) {
            list.push_back({w.id, w.appId, w.title, w.focused, w.minimized});
        }
        m_dock->updateWindows(list);
    }

    QQmlApplicationEngine* m_engine = nullptr;
    FormaTokens* m_tokens = nullptr;
    SkewShellClient* m_client = nullptr;
    SessionActions* m_actions = nullptr;
    SearchModel* m_search = nullptr;
    DockAppsModel* m_dock = nullptr;
    NotificationServer* m_notifications = nullptr;
    std::unique_ptr<LayerWindow> m_notificationWindow;
    int m_notificationInputHeight = 1;
#ifdef SKEW_HAVE_POLKIT
    PolkitAgent* m_polkit = nullptr;
    std::unique_ptr<LayerWindow> m_polkitWindow;
#endif

    QString m_activeMode;
    std::vector<std::unique_ptr<LayerWindow>> m_chrome;
    std::unique_ptr<LayerWindow> m_systemMenu;
    std::unique_ptr<LayerWindow> m_searchOverlay;
    std::unique_ptr<LayerWindow> m_wallpaper;
    bool m_systemMenuOpen = false;
    bool m_searchOpen = false;
};

// When booted from GRUB's "Skew snapshots" menu (D-028), / is a throwaway
// layer: say so, or changes made there vanish at the next boot unexplained.
// SKEW_KERNEL_CMDLINE replaces /proc/cmdline for tests.
static void announceSnapshotBoot(NotificationServer* notifications) {
    QByteArray cmdline = qgetenv("SKEW_KERNEL_CMDLINE");
    if (cmdline.isEmpty()) {
        QFile f(QStringLiteral("/proc/cmdline"));
        if (!f.open(QIODevice::ReadOnly)) {
            return;
        }
        cmdline = f.readAll();
    }
    const QString line = QString::fromUtf8(cmdline);
    if (!line.split(QLatin1Char(' '), Qt::SkipEmptyParts).contains(QStringLiteral("overlayroot=tmpfs:recurse=0"))) {
        return;
    }
    static const QRegularExpression snapRe(QStringLiteral(R"((?:^|\s)rootflags=subvol=@snapshots/(\d+)/snapshot(?:\s|$))"));
    const QRegularExpressionMatch m = snapRe.match(line);
    if (!m.hasMatch()) {
        return;
    }
    const QString n = m.captured(1);
    // Urgency 2 (critical) stays until dismissed.
    notifications->Notify(QStringLiteral("Skew"), 0, QStringLiteral("document-revert"),
                          QStringLiteral("Running snapshot %1").arg(n),
                          QStringLiteral("Changes to the system are temporary and end at the next boot; "
                                         "files in your home folder are kept. To keep this system, run "
                                         "\"sudo skew-rollback %1\" and restart.")
                              .arg(n),
                          {}, {{QStringLiteral("urgency"), 2}}, -1);
}

int main(int argc, char* argv[]) {
    if (qEnvironmentVariableIsEmpty("QT_QPA_PLATFORM")) {
        qputenv("QT_QPA_PLATFORM", "wayland");
    }
    bool isGallery = false;
    for (int i = 1; i < argc; ++i) {
        if (std::strcmp(argv[i], "--gallery") == 0) {
            isGallery = true;
            break;
        }
    }
#if !HAVE_LAYERSHELLQT6
    if (!isGallery && qEnvironmentVariableIsEmpty("QT_WAYLAND_SHELL_INTEGRATION")) {
        std::error_code ec;
        const auto exeDir = std::filesystem::canonical("/proc/self/exe", ec).parent_path();
        if (!ec && !exeDir.empty()) {
            const QByteArray existing = qgetenv("QT_PLUGIN_PATH");
            const QByteArray dirBytes = QByteArray::fromStdString(exeDir.string());
            qputenv("QT_PLUGIN_PATH", existing.isEmpty() ? dirBytes : dirBytes + ":" + existing);
        }
        qputenv("QT_WAYLAND_SHELL_INTEGRATION", "skew-layer-shell");
    }
#else
    Q_UNUSED(isGallery);
#endif

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("skew-shell"));
    app.setOrganizationName(QStringLiteral("Skew Linux"));

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Skew Shell — Forma desktop chrome and overlays"));
    parser.addHelpOption();
    QCommandLineOption galleryOpt(QStringLiteral("gallery"), QStringLiteral("Open the Skew Forma component gallery."));
    QCommandLineOption lightOpt(QStringLiteral("light"), QStringLiteral("Start in light appearance (gallery)."));
    QCommandLineOption darkOpt(QStringLiteral("dark"), QStringLiteral("Start in dark appearance (gallery)."));
    QCommandLineOption densityOpt(QStringLiteral("density"), QStringLiteral("Density: comfortable or compact."), QStringLiteral("density"));
    QCommandLineOption roundnessOpt(QStringLiteral("roundness"), QStringLiteral("Roundness multiplier 0.0..1.5."), QStringLiteral("value"));
    QCommandLineOption motionOpt(QStringLiteral("motion"), QStringLiteral("Motion level: off|reduced|default|playful."), QStringLiteral("level"));
    QCommandLineOption openMenuOpt(QStringLiteral("open-system-menu"), QStringLiteral("Open the Super+Esc system menu on startup."));
    QCommandLineOption openSearchOpt(QStringLiteral("open-search"), QStringLiteral("Open the Super+Space search overlay on startup."));
    parser.addOptions({galleryOpt, lightOpt, darkOpt, densityOpt, roundnessOpt, motionOpt, openMenuOpt, openSearchOpt});
    parser.process(app);

    static FormaTokens tokens;
    FormaSpring::setGlobalTokens(&tokens);

    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    qmlRegisterType<FormaSpring>("Skew.Forma", 1, 0, "FormaSpring");

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("skew"), new SkewSvgProvider());
    auto* appIcons = new AppIconProvider();
    engine.addImageProvider(QStringLiteral("appicon"), appIcons);
    engine.rootContext()->setContextProperty(QStringLiteral("appIcons"), appIcons);
    engine.addImportPath(QStringLiteral("qrc:/qml"));

    if (parser.isSet(galleryOpt)) {
        // Gallery owns its theme preview controls unless overridden on CLI.
        tokens.setRemoteSyncEnabled(false);
        if (parser.isSet(lightOpt)) {
            tokens.setDark(false);
        } else if (parser.isSet(darkOpt)) {
            tokens.setDark(true);
        }
        if (parser.isSet(densityOpt)) {
            tokens.setCompact(parser.value(densityOpt).toLower() == QStringLiteral("compact"));
        }
        if (parser.isSet(roundnessOpt)) {
            bool ok = false;
            double r = parser.value(roundnessOpt).toDouble(&ok);
            if (ok) {
                tokens.setRoundness(r);
            }
        }
        if (parser.isSet(motionOpt)) {
            tokens.setMotionLevel(parser.value(motionOpt));
        }

        engine.load(QUrl(QStringLiteral("qrc:/qml/gallery/GalleryWindow.qml")));
        if (engine.rootObjects().isEmpty()) {
            return 1;
        }
        return app.exec();
    }

    SkewShellClient client(&tokens);
    SessionActions actions;
    SearchModel search(&actions);
    DockAppsModel dock;
    NotificationServer notifications;
#ifdef SKEW_HAVE_POLKIT
    PolkitAgent polkitAgent;
#endif
    ShellOrchestrator orchestrator(&engine, &tokens, &client, &actions, &search, &dock, &notifications);

    QQmlContext* ctx = engine.rootContext();
    ctx->setContextProperty(QStringLiteral("Shell"), &client);
    ctx->setContextProperty(QStringLiteral("SearchModel"), &search);
    ctx->setContextProperty(QStringLiteral("SessionActions"), &actions);
    ctx->setContextProperty(QStringLiteral("DockAppsModel"), &dock);
    ctx->setContextProperty(QStringLiteral("ShellUI"), &orchestrator);
    ctx->setContextProperty(QStringLiteral("Notifications"), &notifications);
    notifications.start();
#ifdef SKEW_HAVE_POLKIT
    ctx->setContextProperty(QStringLiteral("PolkitAgent"), &polkitAgent);
    orchestrator.setPolkitAgent(&polkitAgent);
    // A failed registration is not fatal: the shell runs without an agent.
    polkitAgent.start();
#endif

    if (!client.connectWayland()) {
        qWarning() << "skew-shell: zskew_shell_manager_v1 not advertised; running with default Forma tokens";
    }
    orchestrator.start(parser.isSet(openMenuOpt), parser.isSet(openSearchOpt));
    announceSnapshotBoot(&notifications);

    return app.exec();
}

#include "main.moc"
