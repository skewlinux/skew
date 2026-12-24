#include "UpdatesClient.h"

#include <QFileInfo>

#ifdef SKEW_HAVE_PACKAGEKIT
#include <PackageKit/Daemon>
#include <PackageKit/Transaction>

using PackageKit::Daemon;
using PackageKit::Transaction;
#endif

bool UpdatesClient::available() const {
#ifdef SKEW_HAVE_PACKAGEKIT
    return true;
#else
    return false;
#endif
}

bool UpdatesClient::snapshotEnabled() const {
    return QFileInfo::exists(QStringLiteral("/etc/snapper/configs/root"));
}

bool UpdatesClient::skewSourcePresent() const {
    // Check only the packaged defaults. A custom mirror may use other paths.
    return QFileInfo(QStringLiteral("/etc/apt/sources.list.d/skew.sources")).isReadable()
        && QFileInfo(QStringLiteral("/usr/share/keyrings/skew-archive-keyring.asc")).isReadable();
}

void UpdatesClient::checkForUpdates() {
    if (!available() || busy())
        return;
    clearUpdates();
    start(Refreshing, QStringLiteral("Refreshing the package cache…"));
}

void UpdatesClient::installUpdates() {
    if (!available() || busy() || m_updates.isEmpty())
        return;
    start(Installing, QStringLiteral("Installing updates…"), m_candidates.keys());
}

void UpdatesClient::clearUpdates() {
    m_candidates.clear();
    m_installed.clear();
    m_excluded = false;
    if (!m_updates.isEmpty()) {
        m_updates.clear();
        emit updatesChanged();
    }
}

void UpdatesClient::start(Phase phase, const QString& message, const QStringList& arguments) {
    m_phase = phase;
    m_message = message;
    m_error.clear();
    emit changed();
    submit(phase, arguments);
}

#ifdef SKEW_HAVE_PACKAGEKIT

static QString packageKey(const QString& id) {
    return Transaction::packageName(id) + ':' + Transaction::packageArch(id);
}

void UpdatesClient::package(uint info, const QString& id) {
    if (installing()) {
        m_currentPackage = Transaction::packageName(id);
        emit changed();
    } else if (m_phase == Resolving) {
        m_installed.insert(packageKey(id), Transaction::packageVersion(id));
    } else if (m_phase == Listing) {
        // PackageKit 1.3 packs severity above the low 16 bits of Info.
        // apt also reports held packages and proposed dependency changes.
        switch (info & 0xffff) {
        case Transaction::InfoLow:
        case Transaction::InfoEnhancement:
        case Transaction::InfoNormal:
        case Transaction::InfoBugfix:
        case Transaction::InfoImportant:
        case Transaction::InfoSecurity:
        case Transaction::InfoCritical:
        case Transaction::InfoAvailable:
            m_candidates.insert(id, (info & 0xffff) == Transaction::InfoSecurity
                                    || (info >> 16) == Transaction::InfoSecurity);
            break;
        default:
            m_excluded = true;
        }
    }
}

void UpdatesClient::progress(uint percentage) {
    m_percentage = percentage <= 100 ? int(percentage) : -1;
    emit changed();
}

void UpdatesClient::requireRestart() {
    m_restartRequired = true;
    emit changed();
}

void UpdatesClient::finished(bool success) {
    m_percentage = -1;
    m_currentPackage.clear();
    if (!success || !m_error.isEmpty()) {
        if (m_error.isEmpty())
            m_error = QStringLiteral("The PackageKit transaction did not complete.");
        m_message.clear();
        clearUpdates();  // A partial install can invalidate every cached id.
    } else if (m_phase == Refreshing) {
        start(Listing, QStringLiteral("Checking for updates…"));
        return;
    } else if (m_phase == Listing && !m_candidates.isEmpty()) {
        QStringList names;
        for (auto it = m_candidates.cbegin(); it != m_candidates.cend(); ++it)
            names.append(Transaction::packageName(it.key()));
        names.removeDuplicates();
        start(Resolving, QStringLiteral("Looking up installed versions…"), names);
        return;
    } else if (installing()) {
        clearUpdates();
        m_message = QStringLiteral("Updates installed.");
    } else {
        for (auto it = m_candidates.cbegin(); it != m_candidates.cend(); ++it) {
            const QString& id = it.key();
            m_updates.append(QVariantMap{
                {QStringLiteral("name"), Transaction::packageName(id)},
                {QStringLiteral("oldVersion"), m_installed.value(packageKey(id), QStringLiteral("Unknown"))},
                {QStringLiteral("newVersion"), Transaction::packageVersion(id)},
                {QStringLiteral("security"), it.value()},
            });
        }
        m_message = m_updates.isEmpty() ? QStringLiteral("No updates available.")
                                        : QStringLiteral("Updates available.");
        if (m_excluded)
            m_message += QStringLiteral(" Held packages and dependency changes are not listed.");
        emit updatesChanged();
    }
    m_phase = Idle;
    emit changed();
}

void UpdatesClient::submit(Phase phase, const QStringList& arguments) {
    // PackageKitQt starts asynchronously and disposes each transaction after finished.
    Transaction* tx = nullptr;
    switch (phase) {
    case Refreshing: tx = Daemon::refreshCache(true); break;
    case Listing: tx = Daemon::getUpdates(); break;
    case Resolving: tx = Daemon::resolve(arguments, Transaction::FilterInstalled); break;
    case Installing: tx = Daemon::updatePackages(arguments, Transaction::TransactionFlagOnlyTrusted); break;
    case Idle: return;
    }
    // User-initiated transactions may need a prompt from the session's polkit agent.
    auto hints = Daemon::hints();
    hints.removeAll(QStringLiteral("interactive=false"));
    if (!hints.contains(QStringLiteral("interactive=true")))
        hints.append(QStringLiteral("interactive=true"));
    tx->setHints(hints);
    connect(tx, &Transaction::package, this, [this](Transaction::Info info, const QString& id) {
        package(info, id);
    });
    if (phase == Installing) {
        connect(tx, &Transaction::percentageChanged, this, [this, tx] { progress(tx->percentage()); });
        connect(tx, &Transaction::itemProgress, this, [this](const QString& id) {
            package(Transaction::InfoUpdating, id);
        });
    }
    connect(tx, &Transaction::requireRestart, this, [this](Transaction::Restart restart) {
        if (restart == Transaction::RestartSystem || restart == Transaction::RestartSecuritySystem
            || restart == Transaction::RestartSession || restart == Transaction::RestartSecuritySession)
            requireRestart();
    });
    connect(tx, &Transaction::errorCode, this, [this](Transaction::Error error, const QString& details) {
        m_error = details.trimmed();
        if (m_error.isEmpty())
            m_error = error == Transaction::ErrorNotAuthorized ? QStringLiteral("Permission denied.")
                                                              : QStringLiteral("PackageKit error %1.").arg(error);
        emit changed();
    });
    connect(tx, &Transaction::finished, this, [this, tx](Transaction::Exit status) {
        tx->disconnect(this);
        if (status == Transaction::ExitCancelled && m_error.isEmpty())
            m_error = QStringLiteral("The operation was cancelled.");
        finished(status == Transaction::ExitSuccess);
    });
}

#else
void UpdatesClient::submit(Phase, const QStringList&) {}
#endif
