#include "AppIconProvider.h"
#include "FormaTokens.h"
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>

#include <QDir>
#include <QFile>
#include <QIcon>
#include <QImage>
#include <QSaveFile>
#include <QTemporaryDir>
#include <QtTest>

class AppIconProviderTest : public QObject {
    Q_OBJECT
private slots:
    void loadsFirstExportWithNoIconDirectoryOrGtkSettings();
    void refreshesAnExistingIconAfterTheThemeIsRegenerated();
    void qmlImageReloadsAfterThemeChanges();
};

static bool writeFile(const QString& path, const QByteArray& data)
{
    QSaveFile file(path);
    return file.open(QIODevice::WriteOnly) && file.write(data) == data.size() && file.commit();
}

void AppIconProviderTest::loadsFirstExportWithNoIconDirectoryOrGtkSettings()
{
    QTemporaryDir home;
    QVERIFY(home.isValid());
    const QString icons = home.path() + "/data/icons";
    const QString theme = icons + "/Skew";
    const QString gtk = home.path() + "/config/gtk-3.0";
    qputenv("XDG_DATA_HOME", (home.path() + "/data").toUtf8());
    qputenv("XDG_CONFIG_HOME", (home.path() + "/config").toUtf8());
    QIcon::setThemeSearchPaths({icons});
    QIcon::setThemeName(QStringLiteral("hicolor"));
    AppIconProvider provider;
    const auto pixel = [&provider]() {
        const QImage image = provider.requestImage(QStringLiteral("demo"), nullptr, QSize(32, 32));
        return image.isNull() ? QColor() : image.pixelColor(16, 16);
    };
    QVERIFY(pixel() != QColor("red"));

    QVERIFY(QDir().mkpath(theme + "/scalable"));
    QVERIFY(writeFile(theme + "/scalable/demo.svg", "<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48'><rect width='48' height='48' fill='red'/></svg>"));
    QVERIFY(QDir().mkpath(gtk));
    QVERIFY(writeFile(gtk + "/settings.ini", "[Settings]\ngtk-icon-theme-name=Skew\n"));
    QVERIFY(writeFile(theme + "/index.theme", "[Icon Theme]\nName=Skew\nDirectories=scalable\n"
                                             "[scalable]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n"));
    QTRY_VERIFY_WITH_TIMEOUT(provider.revision() > 0, 3000);
    QTRY_COMPARE_WITH_TIMEOUT(pixel(), QColor("red"), 3000);
}

void AppIconProviderTest::refreshesAnExistingIconAfterTheThemeIsRegenerated()
{
    QTemporaryDir home;
    QVERIFY(home.isValid());
    const QString icons = home.path() + "/data/icons";
    const QString theme = icons + "/Skew";
    const QString config = home.path() + "/config";
    QVERIFY(QDir().mkpath(theme + "/scalable"));
    QVERIFY(QDir().mkpath(config + "/gtk-3.0"));
    qputenv("XDG_DATA_HOME", (home.path() + "/data").toUtf8());
    qputenv("XDG_CONFIG_HOME", config.toUtf8());
    QVERIFY(writeFile(config + "/gtk-3.0/settings.ini", "[Settings]\ngtk-icon-theme-name=Skew\n"));
    const QByteArray index = "[Icon Theme]\nName=Skew\nDirectories=scalable\n"
                             "[scalable]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n";
    const auto svg = [](const char* color) {
        return QByteArray("<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48'>"
                          "<rect width='48' height='48' fill='") + color + "'/></svg>";
    };
    QVERIFY(writeFile(theme + "/index.theme", index));
    QVERIFY(writeFile(theme + "/scalable/demo.svg", svg("red")));
    QIcon::setThemeSearchPaths({icons});
    AppIconProvider provider;
    const auto pixel = [&provider]() {
        const QImage image = provider.requestImage(QStringLiteral("demo?revision=7"), nullptr, QSize(32, 32));
        return image.isNull() ? QColor() : image.pixelColor(16, 16);
    };
    QCOMPARE(pixel(), QColor("red"));
    QVERIFY(writeFile(theme + "/scalable/demo.svg", svg("blue")));
    // skew-themed atomically replaces index.theme after writing all the icons.
    QVERIFY(writeFile(theme + "/index.theme", index));
    QTRY_COMPARE_WITH_TIMEOUT(pixel(), QColor("blue"), 3000);
}

void AppIconProviderTest::qmlImageReloadsAfterThemeChanges()
{
    QTemporaryDir home;
    QVERIFY(home.isValid());
    const QString theme = home.path() + "/data/icons/Skew";
    QVERIFY(QDir().mkpath(theme + "/scalable"));
    QVERIFY(QDir().mkpath(home.path() + "/config/gtk-3.0"));
    qputenv("XDG_DATA_HOME", (home.path() + "/data").toUtf8());
    qputenv("XDG_CONFIG_HOME", (home.path() + "/config").toUtf8());
    QVERIFY(writeFile(home.path() + "/config/gtk-3.0/settings.ini", "[Settings]\ngtk-icon-theme-name=Skew\n"));
    const QByteArray index = "[Icon Theme]\nName=Skew\nDirectories=scalable\n"
                             "[scalable]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n";
    QVERIFY(writeFile(theme + "/index.theme", index));
    QVERIFY(writeFile(theme + "/scalable/demo.svg", "<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48'><rect width='48' height='48' fill='red'/></svg>"));
    QIcon::setThemeSearchPaths({home.path() + "/data/icons"});
    FormaTokens tokens;
    qmlRegisterSingletonInstance("Skew.Forma", 1, 0, "Forma", &tokens);
    QQmlEngine engine;
    auto* provider = new AppIconProvider();
    engine.addImageProvider(QStringLiteral("appicon"), provider);
    engine.rootContext()->setContextProperty(QStringLiteral("appIcons"), provider);
    QQmlComponent component(&engine, QUrl::fromLocalFile(QStringLiteral(SKEW_SHELL_SOURCE_DIR "/qml/components/AppIcon.qml")));
    QVERIFY2(component.isReady(), qPrintable(component.errorString()));
    QScopedPointer<QObject> icon(component.create());
    QVERIFY2(icon, qPrintable(component.errorString()));
    QVERIFY(icon->setProperty("appId", "demo"));
    QObject* image = nullptr;
    for (QObject* child : icon->findChildren<QObject*>()) {
        if (child->property("source").isValid()) { image = child; break; }
    }
    QVERIFY(image);
    const QUrl before = image->property("source").toUrl();
    QVERIFY(!before.isEmpty());
    QVERIFY(writeFile(theme + "/index.theme", index));
    QTRY_VERIFY_WITH_TIMEOUT(provider->revision() > 0, 3000);
    QTRY_VERIFY_WITH_TIMEOUT(image->property("source").toUrl() != before, 3000);
}

QTEST_MAIN(AppIconProviderTest)
#include "AppIconProviderTest.moc"
