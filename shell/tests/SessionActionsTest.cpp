#include "SessionActions.h"

#include <QFile>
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
        const QByteArray oldPath = qgetenv("PATH");
        qputenv("PATH", dir.path().toUtf8());
        SessionActions actions;
        actions.installExtra("winboat");
        QTRY_VERIFY_WITH_TIMEOUT(actions.statusMessage().contains("not installed"), 3000);
        actions.installExtra("winboat");
        QVERIFY(!actions.statusMessage().contains("Another install"));
        QTRY_VERIFY_WITH_TIMEOUT(actions.statusMessage().contains("not installed"), 3000);
        qputenv("PATH", oldPath);
    }
};

QTEST_GUILESS_MAIN(SessionActionsTest)
#include "SessionActionsTest.moc"
