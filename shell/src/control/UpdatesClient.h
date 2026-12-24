#pragma once

#include <QHash>
#include <QMap>
#include <QObject>
#include <QVariantList>

// One client per Control window. A transaction outlives the page's QML Loader.
class UpdatesClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool available READ available CONSTANT)
    Q_PROPERTY(bool snapshotEnabled READ snapshotEnabled CONSTANT)
    Q_PROPERTY(bool skewSourcePresent READ skewSourcePresent NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(bool installing READ installing NOTIFY changed)
    Q_PROPERTY(bool restartRequired READ restartRequired NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(QString lastError READ lastError NOTIFY changed)
    Q_PROPERTY(QString currentPackage READ currentPackage NOTIFY changed)
    Q_PROPERTY(int percentage READ percentage NOTIFY changed)
    Q_PROPERTY(QVariantList updates READ updates NOTIFY updatesChanged)

public:
    bool available() const;
    bool snapshotEnabled() const;
    bool skewSourcePresent() const;
    bool busy() const { return m_phase != Idle; }
    bool installing() const { return m_phase == Installing; }
    bool restartRequired() const { return m_restartRequired; }
    QString message() const { return m_message; }
    QString lastError() const { return m_error; }
    QString currentPackage() const { return m_currentPackage; }
    int percentage() const { return m_percentage; }
    QVariantList updates() const { return m_updates; }

    Q_INVOKABLE void checkForUpdates();
    Q_INVOKABLE void installUpdates();

signals:
    void changed();
    void updatesChanged();

protected:
    enum Phase { Idle, Refreshing, Listing, Resolving, Installing };
    virtual void submit(Phase phase, const QStringList& arguments);
    void package(uint info, const QString& id);
    void progress(uint percentage);
    void requireRestart();
    void finished(bool success);

private:
    void start(Phase phase, const QString& message, const QStringList& arguments = {});
    void clearUpdates();

    Phase m_phase = Idle;
    bool m_restartRequired = false;
    bool m_excluded = false;
    int m_percentage = -1;
    QString m_message;
    QString m_error;
    QString m_currentPackage;
    QMap<QString, bool> m_candidates;  // PackageKit id -> security update
    QHash<QString, QString> m_installed;  // name:architecture -> version
    QVariantList m_updates;
};
