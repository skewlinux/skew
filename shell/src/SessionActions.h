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

signals:
    void statusMessageChanged();
    void spawnRequested(const QString& command);
    void quitSessionRequested();

private:
    void setStatusMessage(const QString& message);
    void logAction(const QString& action) const;
    bool isDryRun() const;
    void callLogin1(const QString& method);

    QString m_statusMessage;
};
