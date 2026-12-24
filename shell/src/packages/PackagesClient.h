#pragma once

#include <QHash>
#include <QObject>
#include <QVariantList>
#include <QVariantMap>

// Skew Packages (the "Packages" entry of Super+Space search): find, install and
// remove Debian packages through PackageKit, like Skew Control's Updates page.
// PackageKit runs apt as root and asks the session's polkit agent; this client
// never runs anything privileged itself.
class PackagesClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool available READ available CONSTANT)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(bool changing READ changing NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(QString lastError READ lastError NOTIFY changed)
    Q_PROPERTY(int percentage READ percentage NOTIFY changed)
    Q_PROPERTY(QVariantList results READ results NOTIFY resultsChanged)
    Q_PROPERTY(QVariantMap details READ details NOTIFY detailsChanged)

public:
    explicit PackagesClient(QObject* parent = nullptr) : QObject(parent) {}

    bool available() const;
    bool busy() const { return m_phase != Idle; }
    bool changing() const { return m_phase == Installing || m_phase == Removing; }
    QString message() const { return m_message; }
    QString lastError() const { return m_error; }
    int percentage() const { return m_percentage; }
    QVariantList results() const { return m_results; }
    QVariantMap details() const { return m_details; }

    // Names containing every word of text (PackageKit SearchNames); with
    // installedOnly, only installed packages. Fewer than 2 characters with
    // installedOnly lists every installed package.
    Q_INVOKABLE void search(const QString& text, bool installedOnly);
    Q_INVOKABLE void showDetails(const QString& id);
    Q_INVOKABLE void install(const QString& id);
    // Never removes packages that depend on this one (allow_deps=false): apt
    // then refuses, and the error is shown instead of a cascade of removals.
    Q_INVOKABLE void remove(const QString& id);

    static constexpr int ResultLimit = 500;

signals:
    void changed();
    void resultsChanged();
    void detailsChanged();

protected:
    enum Phase { Idle, Searching, Details, Installing, Removing };
    virtual void submit(Phase phase, const QStringList& arguments, bool installedOnly);
    // Called by submit()'s transaction (and by tests).
    void package(bool installed, const QString& id, const QString& summary);
    void detail(const QString& id, const QString& description, const QString& url,
                const QString& license, qulonglong size);
    void progress(uint percentage);
    void error(const QString& text);
    void finished(bool success);

private:
    void start(Phase phase, const QString& message, const QStringList& arguments = {},
               bool installedOnly = false);

    Phase m_phase = Idle;
    int m_percentage = -1;
    bool m_truncated = false;
    QString m_message;
    QString m_error;
    QString m_notice;  // "x installed." until the refreshed list arrives
    QString m_lastQuery;
    bool m_lastInstalledOnly = false;
    QString m_pendingId;
    QVariantList m_results;
    QHash<QString, int> m_byName;  // name:arch -> index in m_results
    QVariantMap m_details;
};
