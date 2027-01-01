#include "SessionActions.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QFile>
#include <QProcess>
#include <QStandardPaths>
#include <QStringList>
#include <QVariantMap>

SessionActions::SessionActions(QObject* parent)
    : QObject(parent)
{
}

QString SessionActions::statusMessage() const
{
    return m_statusMessage;
}

void SessionActions::clearStatus()
{
    setStatusMessage(QString());
}

void SessionActions::powerOff()
{
    logAction(QStringLiteral("poweroff"));
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: poweroff"));
        return;
    }
    callLogin1(QStringLiteral("PowerOff"));
}

void SessionActions::reboot()
{
    logAction(QStringLiteral("reboot"));
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: reboot"));
        return;
    }
    callLogin1(QStringLiteral("Reboot"));
}

void SessionActions::suspend()
{
    logAction(QStringLiteral("suspend"));
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: suspend"));
        return;
    }
    callLogin1(QStringLiteral("Suspend"));
}

void SessionActions::lockSession()
{
    logAction(QStringLiteral("lock"));
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: lock"));
        return;
    }
    if (!QProcess::startDetached(QStringLiteral("loginctl"), {QStringLiteral("lock-session")})) {
        setStatusMessage(QStringLiteral("Failed to lock session via loginctl"));
    }
}

void SessionActions::logOut()
{
    logAction(QStringLiteral("logout"));
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: logout"));
        return;
    }
    emit quitSessionRequested();
}

void SessionActions::switchToGamingMode()
{
    logAction(QStringLiteral("gaming-mode"));
    const QString exe = QStandardPaths::findExecutable(QStringLiteral("steamos-session-select"));
    if (exe.isEmpty()) {
        setStatusMessage(QStringLiteral("Gaming Mode needs the skew-play package (Steam in gamescope)"));
        return;
    }
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: gaming-mode"));
        return;
    }
    if (!QProcess::startDetached(exe, {QStringLiteral("gamescope")})) {
        setStatusMessage(QStringLiteral("Failed to launch steamos-session-select"));
    }
}

void SessionActions::openSettings(const QString& section)
{
    logAction(QStringLiteral("settings:") + section);
    const QString exe = QStandardPaths::findExecutable(QStringLiteral("skew-control"));
    if (exe.isEmpty()) {
        setStatusMessage(QStringLiteral("Skew Control (skew-control) is not installed."));
        return;
    }
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: settings:") + section);
        return;
    }
    const QString cmd = section.isEmpty()
        ? exe
        : QStringLiteral("%1 --section %2").arg(exe, section);
    emit spawnRequested(cmd);
}

namespace {
// Where each optional install puts its program (checked before offering to
// install it again).
const QString kBazaarId = QStringLiteral("io.github.kolunmi.Bazaar");
const QString kBazaarExport = QStringLiteral("/var/lib/flatpak/exports/bin/io.github.kolunmi.Bazaar");
#ifdef SKEW_TEST_GET_PATH
const QString kSkewGet = QStringLiteral(SKEW_TEST_GET_PATH);
// The test must try installing even on a host with WinBoat in /opt.
// The test helper is a regular file, so this path cannot exist.
const QString kWinBoat = kSkewGet + QStringLiteral("/winboat");
#else
const QString kSkewGet = QStringLiteral("/usr/lib/skew/skew-get");
const QString kWinBoat = QStringLiteral("/opt/winboat/winboat");
#endif
} // namespace

void SessionActions::installExtra(const QString& what)
{
    logAction(QStringLiteral("install:") + what);
    QString open;
    QString name;
    if (what == QLatin1String("winboat")) {
        name = QStringLiteral("WinBoat");
        if (QFile::exists(kWinBoat)) {
            open = kWinBoat;
        }
    } else if (what == QLatin1String("store")) {
        name = QStringLiteral("Bazaar");
        if (QFile::exists(kBazaarExport)) {
            open = QStringLiteral("flatpak run ") + kBazaarId;
        }
    } else if (what == QLatin1String("packages")) {
        const QString exe = QStandardPaths::findExecutable(QStringLiteral("skew-packages"));
        if (exe.isEmpty()) {
            setStatusMessage(QStringLiteral("Packages (skew-packages) is not installed."));
            return;
        }
        open = exe;
    } else {
        setStatusMessage(QStringLiteral("Unknown install: ") + what);
        return;
    }
    if (isDryRun()) {
        setStatusMessage(QStringLiteral("Dry run: install:%1 (%2)")
                             .arg(what, open.isEmpty() ? QStringLiteral("install") : QStringLiteral("open")));
        return;
    }
    if (!open.isEmpty()) {
        emit spawnRequested(open);
        return;
    }
    if (m_installing) {
        setStatusMessage(QStringLiteral("Another install is still running."));
        return;
    }
    if (!QFile::exists(kSkewGet) || QStandardPaths::findExecutable(QStringLiteral("pkexec")).isEmpty()) {
        setStatusMessage(QStringLiteral("Installing %1 needs skew-get and pkexec.").arg(name));
        return;
    }

    // pkexec asks for the password through Skew's polkit agent. The install
    // keeps running if the search closes; the result is also a notification.
    auto* proc = new QProcess(this);
    proc->setProcessChannelMode(QProcess::MergedChannels);
    m_installing = true;
    setStatusMessage(QStringLiteral("Installing %1… this downloads several hundred MB.").arg(name));
    connect(proc, &QProcess::errorOccurred, this, [this, proc, name](QProcess::ProcessError error) {
        if (error != QProcess::FailedToStart) {
            return;
        }
        m_installing = false;
        const QString message = QStringLiteral("%1 was not installed: failed to start pkexec: %2")
                                    .arg(name, proc->errorString());
        proc->deleteLater();
        setStatusMessage(message);
        notify(name, message);
    });
    connect(proc, &QProcess::finished, this, [this, proc, name, what](int code, QProcess::ExitStatus status) {
        m_installing = false;
        const QStringList lines = QString::fromUtf8(proc->readAll()).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
        const QString last = lines.isEmpty() ? QString() : lines.last().trimmed();
        proc->deleteLater();
        QString message;
        if (status == QProcess::NormalExit && code == 0) {
            message = what == QLatin1String("winboat")
                ? QStringLiteral("WinBoat installed. Log out and back in (docker group), then open it from search.")
                : QStringLiteral("%1 installed. Open it from search.").arg(name);
        } else if (code == 126 || code == 127) {
            // pkexec: the password dialog was dismissed or authorisation failed.
            message = QStringLiteral("%1 was not installed: not authorised.").arg(name);
        } else {
            message = QStringLiteral("%1 was not installed: %2").arg(name, last.isEmpty() ? QStringLiteral("unknown error") : last);
        }
        setStatusMessage(message);
        notify(name, message);
    });
    proc->start(QStringLiteral("pkexec"), {kSkewGet, what});
}

void SessionActions::notify(const QString& summary, const QString& body) const
{
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("/org/freedesktop/Notifications"),
        QStringLiteral("org.freedesktop.Notifications"),
        QStringLiteral("Notify"));
    msg << QStringLiteral("Skew") << uint(0) << QString() << summary << body
        << QStringList() << QVariantMap() << int(-1);
    QDBusConnection::sessionBus().asyncCall(msg);
}

void SessionActions::setStatusMessage(const QString& message)
{
    if (m_statusMessage == message) {
        return;
    }
    m_statusMessage = message;
    emit statusMessageChanged();
}

void SessionActions::logAction(const QString& action) const
{
    if (!qEnvironmentVariableIsSet("SKEW_SHELL_ACTION_LOG")) {
        return;
    }
    const QString path = qEnvironmentVariable("SKEW_SHELL_ACTION_LOG");
    if (path.isEmpty()) {
        return;
    }
    QFile file(path);
    if (file.open(QIODevice::WriteOnly | QIODevice::Append | QIODevice::Text)) {
        file.write((action + QLatin1Char('\n')).toUtf8());
    }
}

bool SessionActions::isDryRun() const
{
    return qEnvironmentVariable("SKEW_SHELL_DRY_RUN") == QLatin1String("1");
}

void SessionActions::callLogin1(const QString& method)
{
    QDBusMessage msg = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.login1"),
        QStringLiteral("/org/freedesktop/login1"),
        QStringLiteral("org.freedesktop.login1.Manager"),
        method);
    msg << true;

    const QDBusMessage reply = QDBusConnection::systemBus().call(msg);
    if (reply.type() == QDBusMessage::ErrorMessage) {
        setStatusMessage(reply.errorMessage());
    }
}
