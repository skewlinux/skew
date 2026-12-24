// skew-packages: find, install and remove Debian packages through PackageKit
// (the "Packages" entry in the Install tab of Super+Space search). An ordinary
// Wayland toplevel, themed over org.skewlinux.Theme1 like Skew Control.

#include "FormaSpring.h"
#include "FormaTokens.h"
#include "PackagesClient.h"
#include "SkewSvgProvider.h"
#include "ThemeClient.h"

#include <QCommandLineParser>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QUrl>

int main(int argc, char* argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("skew-packages"));
    app.setApplicationDisplayName(QStringLiteral("Packages"));
    app.setOrganizationName(QStringLiteral("Skew Linux"));
    // Matches skew-packages.desktop, so the title bar and dock find the icon.
    app.setDesktopFileName(QStringLiteral("skew-packages"));
    QQuickStyle::setStyle(QStringLiteral("Fusion"));

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Skew Packages: find, install and remove Debian packages"));
    parser.addHelpOption();
    parser.addPositionalArgument(QStringLiteral("query"), QStringLiteral("Search to start with."),
                                 QStringLiteral("[query]"));
    parser.process(app);

    static FormaTokens tokens;
    FormaSpring::setGlobalTokens(&tokens);
    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    qmlRegisterType<FormaSpring>("Skew.Forma", 1, 0, "FormaSpring");

    ThemeClient theme(&tokens);
    PackagesClient packages;

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("skew"), new SkewSvgProvider());
    engine.rootContext()->setContextProperty(QStringLiteral("Packages"), &packages);
    engine.rootContext()->setContextProperty(
        QStringLiteral("initialQuery"),
        parser.positionalArguments().isEmpty() ? QString() : parser.positionalArguments().join(QLatin1Char(' ')));
    engine.load(QUrl(QStringLiteral("qrc:/qml/packages/PackagesWindow.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    theme.start();
    return app.exec();
}
