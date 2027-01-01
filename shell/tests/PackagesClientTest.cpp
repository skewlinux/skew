// PackagesClient without PackageKit: submit() is replaced by a recorder and the
// transaction's signals are played back by hand.
#include "PackagesClient.h"

#include <QTest>

class FakeClient : public PackagesClient {
public:
    struct Call {
        Phase phase;
        QStringList arguments;
        bool installedOnly;
    };
    QList<Call> calls;

    void submit(Phase phase, const QStringList& arguments, bool installedOnly) override {
        calls.append({phase, arguments, installedOnly});
    }
    using PackagesClient::detail;
    using PackagesClient::error;
    using PackagesClient::finished;
    using PackagesClient::package;
    using PackagesClient::Phase;
    using PackagesClient::Details;
};

class PackagesClientTest : public QObject {
    Q_OBJECT

private:
    static QVariantMap row(const QVariantList& results, int i) { return results.at(i).toMap(); }

private slots:
#ifdef SKEW_HAVE_PACKAGEKIT
    void shortQueryDoesNotSearch() {
        FakeClient c;
        c.search(QStringLiteral(" v "), false);
        QVERIFY(c.calls.isEmpty());
        QVERIFY(!c.busy());
        QVERIFY(c.message().contains(QStringLiteral("two characters")));
    }

    void installedWithoutQueryListsAll() {
        FakeClient c;
        c.search(QString(), true);
        QCOMPARE(c.calls.size(), 1);
        QVERIFY(c.calls[0].arguments.isEmpty());
        QVERIFY(c.calls[0].installedOnly);
    }

    void searchSplitsWordsAndMergesCandidates() {
        FakeClient c;
        c.search(QStringLiteral("  vim   gtk "), false);
        QCOMPARE(c.calls.size(), 1);
        QCOMPARE(c.calls[0].arguments, (QStringList{QStringLiteral("vim"), QStringLiteral("gtk")}));
        QVERIFY(c.busy());
        // apt reports the candidate and the installed version separately.
        c.package(false, QStringLiteral("vim-gtk3;2:9.1.1-2;amd64;debian-trixie-main"), QStringLiteral("Vi IMproved"));
        c.package(true, QStringLiteral("vim-gtk3;2:9.1.0-1;amd64;installed"), QStringLiteral("Vi IMproved"));
        c.package(false, QStringLiteral("gvim-a;1.0;amd64;debian-trixie-main"), QStringLiteral("other"));
        c.finished(true);
        QVERIFY(!c.busy());
        const QVariantList r = c.results();
        QCOMPARE(r.size(), 2);
        QCOMPARE(row(r, 0).value(QStringLiteral("name")).toString(), QStringLiteral("gvim-a"));
        QCOMPARE(row(r, 1).value(QStringLiteral("name")).toString(), QStringLiteral("vim-gtk3"));
        QVERIFY(row(r, 1).value(QStringLiteral("installed")).toBool());
        QCOMPARE(row(r, 1).value(QStringLiteral("version")).toString(), QStringLiteral("2:9.1.0-1"));
        QCOMPARE(c.message(), QStringLiteral("2 packages."));
    }

    void resultLimit() {
        FakeClient c;
        c.search(QStringLiteral("lib"), false);
        for (int i = 0; i < PackagesClient::ResultLimit + 5; ++i)
            c.package(false, QStringLiteral("lib%1;1;amd64;main").arg(i, 4, 10, QLatin1Char('0')), QString());
        c.finished(true);
        QCOMPARE(c.results().size(), PackagesClient::ResultLimit);
        QVERIFY(c.message().contains(QStringLiteral("refine")));
    }

    void detailsKeepRowAndAddDescription() {
        FakeClient c;
        c.search(QStringLiteral("htop"), false);
        c.package(false, QStringLiteral("htop;3.4;amd64;main"), QStringLiteral("process viewer"));
        c.finished(true);
        c.showDetails(QStringLiteral("htop;3.4;amd64;main"));
        QCOMPARE(c.calls.last().phase, FakeClient::Details);
        c.detail(QStringLiteral("htop;3.4;amd64;main"), QStringLiteral("Long text"), QStringLiteral("https://htop.dev"),
                 QStringLiteral("GPL-2.0+"), 170000);
        c.finished(true);
        const QVariantMap d = c.details();
        QCOMPARE(d.value(QStringLiteral("summary")).toString(), QStringLiteral("process viewer"));
        QCOMPARE(d.value(QStringLiteral("description")).toString(), QStringLiteral("Long text"));
        QCOMPARE(d.value(QStringLiteral("size")).toULongLong(), 170000ull);
    }

    void installRefreshesListWithNotice() {
        FakeClient c;
        c.search(QStringLiteral("htop"), false);
        c.package(false, QStringLiteral("htop;3.4;amd64;main"), QString());
        c.finished(true);
        c.install(QStringLiteral("htop;3.4;amd64;main"));
        QVERIFY(c.changing());
        c.finished(true);
        // The list is searched again; its result keeps the notice in front.
        QCOMPARE(c.calls.size(), 3);
        QCOMPARE(c.calls.last().arguments, QStringList{QStringLiteral("htop")});
        c.package(true, QStringLiteral("htop;3.4;amd64;installed"), QString());
        c.finished(true);
        QCOMPARE(c.message(), QStringLiteral("htop installed. 1 package."));
        QVERIFY(row(c.results(), 0).value(QStringLiteral("installed")).toBool());
    }

    void failedRefreshDoesNotLeakOldSuccessNotice() {
        FakeClient c;
        c.search(QStringLiteral("htop"), false);
        c.finished(true);
        c.install(QStringLiteral("htop;3.4;amd64;main"));
        c.finished(true);
        c.error(QStringLiteral("repository unavailable"));
        c.finished(false);
        c.search(QStringLiteral("vim"), false);
        c.finished(true);
        QCOMPARE(c.message(), QStringLiteral("No packages found."));
    }

    void errorStopsAndIsShown() {
        FakeClient c;
        c.remove(QStringLiteral("libc6;2.41;amd64;installed"));
        c.error(QStringLiteral("libc6 is essential"));
        c.finished(false);
        QVERIFY(!c.busy());
        QCOMPARE(c.lastError(), QStringLiteral("libc6 is essential"));
        QVERIFY(c.message().isEmpty());
        QCOMPARE(c.calls.size(), 1);
    }

    void busyIgnoresNewRequests() {
        FakeClient c;
        c.search(QStringLiteral("abc"), false);
        c.install(QStringLiteral("x;1;amd64;main"));
        c.remove(QStringLiteral("x;1;amd64;main"));
        QCOMPARE(c.calls.size(), 1);
    }
#else
    void unavailableWithoutPackageKit() {
        PackagesClient c;
        QVERIFY(!c.available());
        c.search(QStringLiteral("test"), false);
        c.install(QStringLiteral("test;1;amd64;repo"));
        QVERIFY(!c.busy());
        QVERIFY(c.results().isEmpty());
    }
#endif
};

QTEST_GUILESS_MAIN(PackagesClientTest)
#include "PackagesClientTest.moc"
