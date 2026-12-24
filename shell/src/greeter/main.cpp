// skew-greeter: the Skew login screen. greetd runs it inside cage (a kiosk
// Wayland compositor) as the _greetd user; it asks for a password, starts the
// session through greetd and exits, after which greetd starts skew-session.
//
// Users come from /etc/passwd (UID 1000..59999 with a real shell), the same
// rule as Debian's adduser for "normal" accounts. The last user to log in is
// remembered in $XDG_STATE_HOME (else /var/lib/skew-greeter, which the package
// makes writable for _greetd) and preselected.

#include "FormaSpring.h"
#include "FormaTokens.h"
#include "GreetdClient.h"
#include "SkewSvgProvider.h"

#include <QCommandLineParser>
#include <QDBusInterface>
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QSaveFile>
#include <QStandardPaths>
#include <QUrl>
#include <QVariantMap>

namespace {

QVariantList loginUsers()
{
    QVariantList out;
    QFile passwd(QStringLiteral("/etc/passwd"));
    if (!passwd.open(QIODevice::ReadOnly)) {
        return out;
    }
    while (!passwd.atEnd()) {
        const QStringList f = QString::fromUtf8(passwd.readLine()).trimmed().split(QLatin1Char(':'));
        if (f.size() < 7) {
            continue;
        }
        bool ok = false;
        const int uid = f[2].toInt(&ok);
        const QString shell = f[6];
        if (!ok || uid < 1000 || uid >= 60000 || shell.endsWith(QLatin1String("nologin"))
            || shell.endsWith(QLatin1String("/false"))) {
            continue;
        }
        QString name = f[4].section(QLatin1Char(','), 0, 0).trimmed();
        if (name.isEmpty()) {
            name = f[0];
        }
        out.append(QVariantMap{{QStringLiteral("login"), f[0]}, {QStringLiteral("name"), name}});
    }
    return out;
}

QString stateFile()
{
    QString dir = qEnvironmentVariable("XDG_STATE_HOME");
    if (dir.isEmpty()) {
        dir = QStringLiteral("/var/lib/skew-greeter");
    }
    return dir + QStringLiteral("/last-user");
}

QString lastUser()
{
    QFile f(stateFile());
    return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()).trimmed() : QString();
}

void rememberUser(const QString& login)
{
    QDir().mkpath(QFileInfo(stateFile()).absolutePath());
    QSaveFile f(stateFile());
    if (f.open(QIODevice::WriteOnly)) {
        f.write(login.toUtf8() + '\n');
        f.commit();
    }
}

} // namespace

class Power : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    Q_INVOKABLE void powerOff() { call(QStringLiteral("PowerOff")); }
    Q_INVOKABLE void reboot() { call(QStringLiteral("Reboot")); }

private:
    static void call(const QString& method)
    {
        QDBusInterface login1(QStringLiteral("org.freedesktop.login1"), QStringLiteral("/org/freedesktop/login1"),
                              QStringLiteral("org.freedesktop.login1.Manager"), QDBusConnection::systemBus());
        login1.call(QDBus::NoBlock, method, true); // interactive: polkit decides
    }
};

int main(int argc, char* argv[])
{
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("skew-greeter"));
    app.setOrganizationName(QStringLiteral("Skew Linux"));
    QQuickStyle::setStyle(QStringLiteral("Fusion"));

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("Skew login screen for greetd"));
    parser.addHelpOption();
    QCommandLineOption cmd(QStringLiteral("cmd"), QStringLiteral("Session to start (default /usr/bin/skew-session)."),
                           QStringLiteral("command"), QStringLiteral("/usr/bin/skew-session"));
    parser.addOption(cmd);
    parser.process(app);

    static FormaTokens tokens; // built-in Forma defaults: the user's theme is not readable here
    FormaSpring::setGlobalTokens(&tokens);
    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    qmlRegisterType<FormaSpring>("Skew.Forma", 1, 0, "FormaSpring");

    GreetdClient greetd(parser.value(cmd).split(QLatin1Char(' '), Qt::SkipEmptyParts));
    Power power;
    QObject::connect(&greetd, &GreetdClient::started, &app, [&app] { app.quit(); });

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("skew"), new SkewSvgProvider());
    auto* ctx = engine.rootContext();
    ctx->setContextProperty(QStringLiteral("Greetd"), &greetd);
    ctx->setContextProperty(QStringLiteral("Power"), &power);
    ctx->setContextProperty(QStringLiteral("users"), loginUsers());
    ctx->setContextProperty(QStringLiteral("lastUser"), lastUser());
    QObject::connect(&greetd, &GreetdClient::started, &app, [&engine] {
        const QString login = engine.rootObjects().value(0)->property("selectedLogin").toString();
        if (!login.isEmpty()) {
            rememberUser(login);
        }
    }, Qt::DirectConnection);
    engine.load(QUrl(QStringLiteral("qrc:/qml/greeter/GreeterWindow.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    return app.exec();
}

#include "main.moc"
