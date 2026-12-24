#include "WinBoatApps.h"

#include <QTemporaryFile>
#include <QtTest>

class WinBoatAppsTest : public QObject {
    Q_OBJECT
private slots:
    void namesOnly()
    {
        QTemporaryFile cache;
        QVERIFY(cache.open());
        cache.write(R"({" Paint ":0,"Word":3," ":1,"invalid":"exe","negative":-1})");
        QVERIFY(cache.flush());
        QCOMPARE(winBoatAppNames(cache.fileName()), QStringList({"Paint", "Word"}));
        cache.write("invalid");
        QVERIFY(cache.flush());
        QVERIFY(winBoatAppNames(cache.fileName()).isEmpty());
        QVERIFY(winBoatAppNames(cache.fileName() + ".missing").isEmpty());
    }
};

QTEST_GUILESS_MAIN(WinBoatAppsTest)
#include "WinBoatAppsTest.moc"
