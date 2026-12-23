#pragma once

#include <QByteArray>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>
#include <functional>

// Skew Studio's state: the recent project folders, the open project as the
// `skew` CLI describes it, and the one command currently running. Every action
// runs the `skew` binary with an argument list (never a shell) and then reads
// the project again, so the page shows what skew says, not what was clicked.
class StudioController : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList recent READ recent NOTIFY recentChanged)
    // `skew status --json`, each service with its "state"; empty when no project.
    Q_PROPERTY(QVariantMap project READ project NOTIFY projectChanged)
    Q_PROPERTY(QString path READ path NOTIFY pathChanged)
    Q_PROPERTY(QString busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(QString notice READ notice NOTIFY noticeChanged)

public:
    explicit StudioController(const QString& settingsFile, QObject* parent = nullptr);

    QVariantList recent() const;
    QVariantMap project() const { return m_project; }
    QString path() const { return m_path; }
    QString busy() const { return m_busy; }
    QString error() const;
    QString notice() const { return m_notice; }

    Q_INVOKABLE void openPath(const QString& dir);
    Q_INVOKABLE void openFolder(const QUrl& folder);
    Q_INVOKABLE void forget(const QString& dir);
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void trust();
    Q_INVOKABLE void untrust();
    Q_INVOKABLE void installToolchains();  // only after the user confirmed
    Q_INVOKABLE void startServices();
    Q_INVOKABLE void stopServices();
    Q_INVOKABLE void openTerminal();
    Q_INVOKABLE void exportTo(const QUrl& file);
    Q_INVOKABLE void restore(const QUrl& archive, const QUrl& parentFolder, const QString& folderName);
    Q_INVOKABLE void create(const QUrl& folder, const QString& name, const QStringList& toolchains);

    Q_INVOKABLE QString localPath(const QUrl& url) const;
    Q_INVOKABLE QString folderName(const QUrl& url) const;
    Q_INVOKABLE QString projectNameFor(const QString& folderName) const;
    Q_INVOKABLE QUrl defaultExportFile() const;
    // Where the folder and archive dialogs start.
    Q_INVOKABLE QUrl homeFolder() const;

signals:
    void recentChanged();
    void projectChanged();
    void pathChanged();
    void busyChanged();
    void errorChanged();
    void noticeChanged();

private:
    struct Result {
        int exitCode = 0;
        QByteArray out;
        QByteArray err;
    };
    using Done = std::function<void(const Result&)>;

    void run(const QStringList& args, const Done& done);
    // A user action: clears messages, runs, keeps the outcome, reads the project
    // again. `report` shows what skew printed, for results the page cannot show.
    void act(const QString& label, const QStringList& args, bool report = false,
             const std::function<void()>& onOk = {});
    void load(const QString& dir);
    void loadServiceStates();
    void remember(const QString& dir);
    void setBusy(const QString& label);
    void setProject(const QVariantMap& project);
    void setPath(const QString& path);
    void setNotice(const QString& notice);
    void setActionError(const QString& error);
    void setLoadError(const QString& error);

    QString m_settingsFile;
    QString m_program;
    QVariantMap m_project;
    QString m_path;
    QString m_busy;
    QString m_actionError;
    QString m_loadError;
    QString m_notice;
};
