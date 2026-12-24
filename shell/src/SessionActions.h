#pragma once

#include <QObject>
#include <QString>

class SessionActions : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusMessageChanged)

public:
    explicit SessionActions(QObject* parent = nullptr);

    QString statusMessage() const;

    Q_INVOKABLE void clearStatus();
    Q_INVOKABLE void powerOff();
    Q_INVOKABLE void reboot();
    Q_INVOKABLE void suspend();
    Q_INVOKABLE void lockSession();
    Q_INVOKABLE void logOut();
    Q_INVOKABLE void switchToGamingMode();
    Q_INVOKABLE void openSettings(const QString& section = QString());
    // Install tab of Super+Space search: "winboat", "packages" or "store".
    // Opens the app when it is installed, otherwise installs it (skew-get via
    // pkexec; "packages" ships with Skew and is only opened).
    Q_INVOKABLE void installExtra(const QString& what);

signals:
    void statusMessageChanged();
    void spawnRequested(const QString& command);
    void quitSessionRequested();

private:
    void setStatusMessage(const QString& message);
    void logAction(const QString& action) const;
    bool isDryRun() const;
    void callLogin1(const QString& method);
    void notify(const QString& summary, const QString& body) const;

    QString m_statusMessage;
    bool m_installing = false;
};
