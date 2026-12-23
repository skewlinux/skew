#include "SessionActions.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QFile>
#include <QProcess>
#include <QStandardPaths>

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
        setStatusMessage(QStringLiteral("Gaming Mode (steamos-session-select) arrives in M9 — Skew Play"));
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
        setStatusMessage(QStringLiteral("Skew Control arrives in M6. Edit ~/.config/skew/compositor.toml."));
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
