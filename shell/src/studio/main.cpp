// skew-studio: the graphical front end of the `skew` command (M8, D-027). An
// ordinary Wayland toplevel, themed over org.skewlinux.Theme1 like Skew Control.

#include "FormaSpring.h"
#include "FormaTokens.h"
#include "SkewSvgProvider.h"
#include "StudioController.h"
#include "ThemeClient.h"

#include <QCommandLineParser>
#include <QDir>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QStandardPaths>
#include <QUrl>

int main(int argc, char* argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("skew-studio"));
    app.setApplicationDisplayName(QStringLiteral("Skew Studio"));
    app.setOrganizationName(QStringLiteral("Skew Linux"));
    // Matches skew-studio.desktop, so the title bar and dock find the icon.
    app.setDesktopFileName(QStringLiteral("skew-studio"));
    // The file dialogs are Qt Quick Controls; Fusion follows the window palette.
    QQuickStyle::setStyle(QStringLiteral("Fusion"));

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Skew Studio: projects, trust and services"));
    parser.addHelpOption();
    parser.addPositionalArgument(QStringLiteral("directory"), QStringLiteral("Project folder to open."),
                                 QStringLiteral("[directory]"));
    parser.process(app);

    static FormaTokens tokens;
    FormaSpring::setGlobalTokens(&tokens);
    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    qmlRegisterType<FormaSpring>("Skew.Forma", 1, 0, "FormaSpring");

    ThemeClient theme(&tokens);
    StudioController studio(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation)
                            + QStringLiteral("/skew/studio.ini"));

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("skew"), new SkewSvgProvider());
    engine.rootContext()->setContextProperty(QStringLiteral("Studio"), &studio);
    engine.load(QUrl(QStringLiteral("qrc:/qml/studio/StudioWindow.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    theme.start();
    if (!parser.positionalArguments().isEmpty()) {
        studio.openPath(parser.positionalArguments().first());
    }
    return app.exec();
}
