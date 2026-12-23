#include "UpdatesClient.h"

#include <QTest>

#ifdef SKEW_HAVE_PACKAGEKIT
#include <PackageKit/Transaction>
using PackageKit::Transaction;

// Record requests and replay daemon events without touching the system bus.
struct FakeClient : UpdatesClient {
    using UpdatesClient::finished;
    using UpdatesClient::package;
    using UpdatesClient::progress;
    using UpdatesClient::requireRestart;

    QStringList requests;
    QStringList arguments;
    void submit(Phase phase, const QStringList& args) override {
        switch (phase) {
        case Refreshing: requests << "refresh"; break;
        case Listing: requests << "list"; break;
        case Resolving: requests << "resolve"; break;
        case Installing: requests << "install"; break;
        case Idle: QFAIL("Unexpected idle request");
        }
        arguments = args;
    }
};
#endif

class UpdatesClientTest : public QObject {
    Q_OBJECT

private slots:
#ifdef SKEW_HAVE_PACKAGEKIT
    void updateCycle() {
        FakeClient client;
        client.installUpdates();
        QVERIFY(client.requests.isEmpty());
        client.checkForUpdates();
        client.checkForUpdates();
        QVERIFY(client.busy());
        QCOMPARE(client.requests, QStringList{"refresh"});
        client.finished(true);
        QCOMPARE(client.requests.last(), "list");
        const QString amd = QStringLiteral("foo;2.0;amd64;repo");
        const QString arm = QStringLiteral("foo;2.1;arm64;repo");
        client.package(Transaction::InfoNormal, arm);
        client.package(Transaction::InfoSecurity | (Transaction::InfoSecurity << 16), amd);
        client.package(Transaction::InfoBlocked, "held;2;amd64;repo");
        client.package(Transaction::InfoRemove, "removed;1;amd64;repo");
        client.package(Transaction::InfoInstall, "extra;1;amd64;repo");
        client.finished(true);
        QCOMPARE(client.requests.last(), "resolve");
        QCOMPARE(client.arguments, QStringList{"foo"});
        QVERIFY(client.updates().isEmpty());
        client.package(Transaction::InfoInstalled, "foo;1.0;amd64;manual:repo");
        client.package(Transaction::InfoInstalled, "foo;1.1;arm64;auto:repo");
        client.finished(true);
        QVERIFY(!client.busy());
        QCOMPARE(client.updates().size(), 2);
        const auto first = client.updates().first().toMap();
        QCOMPARE(first.value("name").toString(), "foo");
        QCOMPARE(first.value("oldVersion").toString(), "1.0");
        QCOMPARE(first.value("newVersion").toString(), "2.0");
        QVERIFY(first.value("security").toBool());
        QCOMPARE(client.updates().last().toMap().value("oldVersion").toString(), "1.1");
        QVERIFY(!client.updates().last().toMap().value("security").toBool());

        client.installUpdates();
        client.installUpdates();
        client.checkForUpdates();
        QCOMPARE(client.requests.size(), 4);
        QCOMPARE(client.requests.last(), "install");
        QCOMPARE(client.arguments, (QStringList{amd, arm}));
        QVERIFY(client.installing());
        client.package(Transaction::InfoUpdating, amd);
        client.progress(45);
        QCOMPARE(client.percentage(), 45);
        QCOMPARE(client.currentPackage(), "foo");
        client.progress(101);
        QCOMPARE(client.percentage(), -1);
        client.requireRestart();
        client.finished(true);
        QVERIFY(!client.busy());
        QVERIFY(client.currentPackage().isEmpty());
        QVERIFY(client.updates().isEmpty());
        QVERIFY(!client.message().isEmpty());
        client.checkForUpdates();
        QVERIFY(client.restartRequired());
    }

    void failureAndRetry() {
        FakeClient client;
        client.checkForUpdates();
        client.finished(true);
        client.package(Transaction::InfoNormal, "foo;2;amd64;repo");
        client.finished(true);
        client.finished(true);
        client.installUpdates();
        QVERIFY(client.installing());
        client.finished(false);
        QVERIFY(!client.lastError().isEmpty());
        QVERIFY(!client.busy());
        QVERIFY(client.updates().isEmpty());
        client.installUpdates();
        QCOMPARE(client.requests.size(), 4);

        client.checkForUpdates();
        QVERIFY(client.lastError().isEmpty());
        client.finished(true);
        client.finished(true);
        QVERIFY(!client.busy());
        QVERIFY(client.updates().isEmpty());
        QCOMPARE(client.message(), "No updates available.");
    }
#else
    void unavailable() {
        UpdatesClient client;
        QVERIFY(!client.available());
        client.checkForUpdates();
        client.installUpdates();
        QVERIFY(!client.busy());
        QVERIFY(client.updates().isEmpty());
    }
#endif
};

QTEST_GUILESS_MAIN(UpdatesClientTest)
#include "UpdatesClientTest.moc"
