#include "SessionActions.h"

#include <QFile>
#include <QScopeGuard>
#include <QTemporaryDir>
#include <QtTest>

class SessionActionsTest : public QObject {
    Q_OBJECT
private slots:
    void failedStartDoesNotBlockLaterInstalls()
    {
        QTemporaryDir dir;
        QVERIFY(dir.isValid());
        QFile pkexec(dir.filePath("pkexec"));
        QVERIFY(pkexec.open(QIODevice::WriteOnly));
        QVERIFY(pkexec.write("#!/nonexistent/skew-test-interpreter\n") > 0);
        pkexec.close();
        QVERIFY(pkexec.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner | QFileDevice::ExeOwner));
        const char* const environment[] = {"PATH", "SKEW_SHELL_DRY_RUN", "SKEW_SHELL_ACTION_LOG",
                                           "DBUS_SESSION_BUS_ADDRESS"};
        QList<QByteArray> previous;
        for (const char* key : environment)
            previous.append(qgetenv(key));
        const auto restore = qScopeGuard([&] {
            for (qsizetype i = 0; i < previous.size(); ++i) {
                if (previous[i].isNull())
                    qunsetenv(environment[i]);
                else
                    qputenv(environment[i], previous[i]);
            }
        });
        qputenv("PATH", dir.path().toUtf8());
        qunsetenv("SKEW_SHELL_DRY_RUN");
        qunsetenv("SKEW_SHELL_ACTION_LOG");
        qputenv("DBUS_SESSION_BUS_ADDRESS", "unix:path=" + dir.filePath("no-session-bus").toUtf8());
        SessionActions actions;
        QSignalSpy statusChanges(&actions, &SessionActions::statusMessageChanged);
        for (int attempt = 0; attempt < 2; ++attempt) {
            statusChanges.clear();
            actions.installExtra("winboat");
            QTRY_VERIFY_WITH_TIMEOUT(actions.statusMessage().contains("failed to start pkexec"), 3000);
            QCOMPARE(statusChanges.size(), 2); // Installing, then failed; neither attempt was rejected.
        }
    }
};

QTEST_GUILESS_MAIN(SessionActionsTest)
#include "SessionActionsTest.moc"
