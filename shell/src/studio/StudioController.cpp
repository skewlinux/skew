#include "StudioController.h"

#include "StudioOutput.h"

#include <QDate>
#include <QDir>
#include <QFileInfo>
#include <QProcess>
#include <QSettings>
#include <QStandardPaths>

namespace {
const QString kRecentKey = QStringLiteral("recent/paths");
constexpr int kMaxRecent = 10;
}  // namespace

StudioController::StudioController(const QString& settingsFile, QObject* parent)
    : QObject(parent), m_settingsFile(settingsFile),
      m_program(QStandardPaths::findExecutable(QStringLiteral("skew"))) {
    if (m_program.isEmpty()) {
        m_loadError = QStringLiteral("The skew command was not found. Install the skew-cli package.");
    }
}

QVariantList StudioController::recent() const {
    const QSettings settings(m_settingsFile, QSettings::IniFormat);
    QVariantList list;
    const auto paths = settings.value(kRecentKey).toStringList();
    for (const auto& path : paths) {
        list.append(QVariantMap{
            {QStringLiteral("path"), path},
            {QStringLiteral("name"), QFileInfo(path).fileName()},
        });
    }
    return list;
}

void StudioController::remember(const QString& dir) {
    QSettings settings(m_settingsFile, QSettings::IniFormat);
    auto paths = settings.value(kRecentKey).toStringList();
    if (paths.value(0) == dir) {
        return;
    }
    paths.removeAll(dir);
    paths.prepend(dir);
    settings.setValue(kRecentKey, paths.mid(0, kMaxRecent));
    settings.sync();
    emit recentChanged();
}

void StudioController::forget(const QString& dir) {
    QSettings settings(m_settingsFile, QSettings::IniFormat);
    auto paths = settings.value(kRecentKey).toStringList();
    paths.removeAll(dir);
    settings.setValue(kRecentKey, paths);
    settings.sync();
    if (dir == m_path && m_busy.isEmpty()) {
        setProject({});
        setPath({});
        setActionError({});
        setLoadError({});
        setNotice({});
    }
    emit recentChanged();
}

QString StudioController::error() const {
    if (m_actionError.isEmpty() || m_loadError.isEmpty() || m_actionError == m_loadError) {
        return m_actionError.isEmpty() ? m_loadError : m_actionError;
    }
    return m_actionError + QLatin1Char('\n') + m_loadError;
}

void StudioController::run(const QStringList& args, const Done& done) {
    auto* process = new QProcess(this);
    connect(process, &QProcess::finished, this, [process, done](int code, QProcess::ExitStatus status) {
        process->deleteLater();
        done({status == QProcess::NormalExit ? code : -1, process->readAllStandardOutput(),
              process->readAllStandardError()});
    });
    connect(process, &QProcess::errorOccurred, this, [process, done](QProcess::ProcessError error) {
        // Every other error is followed by finished().
        if (error == QProcess::FailedToStart) {
            process->deleteLater();
            done({-1, {}, process->errorString().toUtf8()});
        }
    });
    process->start(m_program, args);
    // Nothing here answers questions: a command that asks one must fail, not hang.
    process->closeWriteChannel();
}

void StudioController::act(const QString& label, const QStringList& args, bool report,
                           const std::function<void()>& onOk) {
    if (!m_busy.isEmpty() || m_program.isEmpty()) {
        return;
    }
    setActionError({});
    setNotice({});
    setBusy(label);
    run(args, [this, report, onOk](const Result& result) {
        setBusy({});
        if (result.exitCode != 0) {
            setActionError(studio::failureText(result.exitCode, result.err, result.out));
        } else {
            if (report) {
                setNotice(QString::fromUtf8(result.out).trimmed());
            }
            if (onOk) {
                onOk();
                return;
            }
        }
        if (!m_path.isEmpty()) {
            load(m_path);
        }
    });
}

void StudioController::openPath(const QString& dir) {
    if (dir.isEmpty() || !m_busy.isEmpty()) {
        return;
    }
    // Absolute, so skew can never read it as an option.
    const auto absolute = QDir::cleanPath(QDir(dir).absolutePath());
    if (absolute != m_path) {
        setProject({});
        setPath(absolute);
    }
    setActionError({});
    setNotice({});
    load(absolute);
}

void StudioController::openFolder(const QUrl& folder) { openPath(localPath(folder)); }

void StudioController::refresh() {
    if (!m_path.isEmpty() && m_busy.isEmpty()) {
        load(m_path);
    }
}

void StudioController::load(const QString& dir) {
    if (m_program.isEmpty()) {
        return;
    }
    setBusy(QStringLiteral("Reading project…"));
    run({QStringLiteral("status"), QStringLiteral("--json"), dir}, [this](const Result& result) {
        QString error;
        std::optional<QVariantMap> status;
        if (result.exitCode == 0) {
            status = studio::parseStatus(result.out, &error);
        } else {
            error = studio::failureText(result.exitCode, result.err, result.out);
        }
        if (!status) {
            setProject({});
            setLoadError(error);
            setBusy({});
            return;
        }
        setLoadError({});
        // skew finds the project from any directory inside it.
        const auto root = status->value(QStringLiteral("root")).toString();
        setPath(root);
        remember(root);
        // Keep the last known states until the new ones arrive (no flicker).
        QVariantMap states;
        const auto before = m_project.value(QStringLiteral("services")).toList();
        for (const auto& value : before) {
            const auto service = value.toMap();
            states.insert(service.value(QStringLiteral("name")).toString(), service.value(QStringLiteral("state")));
        }
        auto services = status->value(QStringLiteral("services")).toList();
        for (auto& value : services) {
            auto service = value.toMap();
            service.insert(QStringLiteral("state"),
                           states.value(service.value(QStringLiteral("name")).toString(), QString()));
            value = service;
        }
        status->insert(QStringLiteral("services"), services);
        setProject(*status);
        if (!services.isEmpty() && status->value(QStringLiteral("podman")).toBool()) {
            loadServiceStates();
        } else {
            setBusy({});
        }
    });
}

void StudioController::loadServiceStates() {
    run({QStringLiteral("services"), QStringLiteral("status"), QStringLiteral("--json"), m_path},
        [this](const Result& result) {
            QString error;
            std::optional<QVariantMap> states;
            if (result.exitCode == 0) {
                states = studio::parseServiceStates(result.out, &error);
            } else {
                error = studio::failureText(result.exitCode, result.err, result.out);
            }
            setLoadError(error);
            auto project = m_project;
            auto services = project.value(QStringLiteral("services")).toList();
            for (auto& value : services) {
                auto service = value.toMap();
                service.insert(QStringLiteral("state"),
                               states ? states->value(service.value(QStringLiteral("name")).toString()) : QString());
                value = service;
            }
            project.insert(QStringLiteral("services"), services);
            setProject(project);
            setBusy({});
        });
}

void StudioController::trust() {
    // The hash of what the page showed: skew refuses if the file changed since.
    act(QStringLiteral("Trusting…"), {QStringLiteral("trust"), QStringLiteral("--sha256"),
                                      m_project.value(QStringLiteral("sha256")).toString(), m_path});
}

void StudioController::untrust() {
    act(QStringLiteral("Revoking trust…"), {QStringLiteral("untrust"), m_path});
}

void StudioController::installToolchains() {
    act(QStringLiteral("Installing toolchains…"),
        {QStringLiteral("toolchains"), QStringLiteral("install"), QStringLiteral("--yes"), m_path});
}

void StudioController::startServices() {
    act(QStringLiteral("Starting services…"), {QStringLiteral("services"), QStringLiteral("up"), m_path});
}

void StudioController::stopServices() {
    act(QStringLiteral("Stopping services…"), {QStringLiteral("stop"), m_path});
}

void StudioController::openTerminal() {
    act(QStringLiteral("Opening…"), {QStringLiteral("open"), m_path});
}

void StudioController::exportTo(const QUrl& file) {
    const auto target = localPath(file);
    if (!target.isEmpty()) {
        act(QStringLiteral("Exporting…"), {QStringLiteral("export"), QStringLiteral("--output"), target, m_path},
            true);
    }
}

void StudioController::restore(const QUrl& archive, const QUrl& parentFolder, const QString& folderName) {
    const auto source = localPath(archive);
    const auto parent = localPath(parentFolder);
    if (source.isEmpty() || parent.isEmpty()) {
        return;
    }
    if (folderName.isEmpty() || folderName.contains(QLatin1Char('/')) || folderName == QLatin1String(".")
        || folderName == QLatin1String("..")) {
        setActionError(QStringLiteral("Give the restored project a plain folder name."));
        return;
    }
    const auto dest = QDir(parent).filePath(folderName);
    act(QStringLiteral("Restoring…"), {QStringLiteral("restore"), source, dest}, true, [this, dest] {
        const auto notice = m_notice;
        openPath(dest);
        setNotice(notice);
    });
}

void StudioController::create(const QUrl& folder, const QString& name, const QStringList& toolchains) {
    const auto dir = localPath(folder);
    if (dir.isEmpty()) {
        return;
    }
    QStringList args{QStringLiteral("init"), QStringLiteral("--name=") + name};
    for (const auto& toolchain : toolchains) {
        args << QStringLiteral("--toolchain=") + toolchain;
    }
    args << dir;
    act(QStringLiteral("Creating project…"), args, true, [this, dir] {
        const auto notice = m_notice;
        openPath(dir);
        setNotice(notice);
    });
}

QString StudioController::localPath(const QUrl& url) const {
    return url.isLocalFile() ? QDir::cleanPath(url.toLocalFile()) : QString();
}

QString StudioController::folderName(const QUrl& url) const { return QFileInfo(localPath(url)).fileName(); }

QString StudioController::projectNameFor(const QString& folderName) const {
    return studio::projectNameFor(folderName);
}

QUrl StudioController::defaultExportFile() const {
    const auto name = m_project.value(QStringLiteral("name")).toString();
    const auto file = QStringLiteral("%1-%2.tar.gz")
                          .arg(name, QDate::currentDate().toString(Qt::ISODate));
    // Beside the project: skew refuses to write inside it.
    return QUrl::fromLocalFile(QFileInfo(m_path).dir().filePath(file));
}

QUrl StudioController::homeFolder() const { return QUrl::fromLocalFile(QDir::homePath()); }

void StudioController::setBusy(const QString& label) {
    if (label != m_busy) {
        m_busy = label;
        emit busyChanged();
    }
}

void StudioController::setProject(const QVariantMap& project) {
    if (project != m_project) {
        m_project = project;
        emit projectChanged();
    }
}

void StudioController::setPath(const QString& path) {
    if (path != m_path) {
        m_path = path;
        emit pathChanged();
    }
}

void StudioController::setNotice(const QString& notice) {
    if (notice != m_notice) {
        m_notice = notice;
        emit noticeChanged();
    }
}

void StudioController::setActionError(const QString& error) {
    if (error != m_actionError) {
        m_actionError = error;
        emit errorChanged();
    }
}

void StudioController::setLoadError(const QString& error) {
    if (error != m_loadError) {
        m_loadError = error;
        emit errorChanged();
    }
}
