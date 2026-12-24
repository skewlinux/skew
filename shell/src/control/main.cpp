// skew-control: Skew Control, the settings app (M6). An ordinary Wayland
// toplevel (not a layer surface): it gets its theme from org.skewlinux.Theme1
// rather than the compositor's shell protocol, which only the shell binds.

#include "FormaSpring.h"
#include "FormaTokens.h"
#include "SkewSvgProvider.h"
#include "SettingsClient.h"
#include "SystemTool.h"
#include "ThemeClient.h"
#include "UpdatesClient.h"

#include <QCommandLineParser>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QUrl>

int main(int argc, char* argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("skew-control"));
    app.setApplicationDisplayName(QStringLiteral("Skew Control"));
    app.setOrganizationName(QStringLiteral("Skew Linux"));
    // Matches org.skewlinux.Control.desktop, so the compositor and dock can
    // map the window to its launcher.
    app.setDesktopFileName(QStringLiteral("org.skewlinux.Control"));

    UpdatesClient updates;
    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Skew Control: system settings"));
    parser.addHelpOption();
    // `--section` is what the shell passes (SessionActions::openSettings); an
    // unknown section (e.g. "general") opens the first page.
    const auto pageHelp = QStringLiteral("Page to open: displays, network, bluetooth, sound, power, appearance, desktop, "
                                         "keyboard, apps, users, region, datetime, updates or about.");
    QCommandLineOption pageOpt(QStringLiteral("section"), pageHelp, QStringLiteral("section"), QStringLiteral("appearance"));
    parser.addOption(pageOpt);
    parser.process(app);

    static FormaTokens tokens;
    FormaSpring::setGlobalTokens(&tokens);
    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    qmlRegisterType<FormaSpring>("Skew.Forma", 1, 0, "FormaSpring");

    ThemeClient theme(&tokens);
    SettingsClient settings;
    SystemTool sys;

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("skew"), new SkewSvgProvider());
    engine.rootContext()->setContextProperty(QStringLiteral("Theme"), &theme);
    engine.rootContext()->setContextProperty(QStringLiteral("Settings"), &settings);
    engine.rootContext()->setContextProperty(QStringLiteral("Sys"), &sys);
    engine.rootContext()->setContextProperty(QStringLiteral("Updates"), &updates);
    engine.rootContext()->setContextProperty(QStringLiteral("initialPage"), parser.value(pageOpt));
    engine.load(QUrl(QStringLiteral("qrc:/qml/control/ControlWindow.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    theme.start();
    settings.start();
    return app.exec();
}
