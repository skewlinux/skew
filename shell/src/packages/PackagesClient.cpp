#include "PackagesClient.h"

#include <algorithm>

#ifdef SKEW_HAVE_PACKAGEKIT
#include <PackageKit/Daemon>
#include <PackageKit/Details>
#include <PackageKit/Transaction>

using PackageKit::Daemon;
using PackageKit::Transaction;
#endif

// "name;version;arch;data" (PackageKit package id); data is "installed" or
// "auto:..." for installed packages with the apt backend, the origin otherwise.
static QStringList idParts(const QString& id) {
    QStringList parts = id.split(QLatin1Char(';'));
    while (parts.size() < 4)
        parts.append(QString());
    return parts;
}

bool PackagesClient::available() const {
#ifdef SKEW_HAVE_PACKAGEKIT
    return true;
#else
    return false;
#endif
}

void PackagesClient::search(const QString& text, bool installedOnly) {
    if (!available() || busy())
        return;
    const QString query = text.simplified();
    m_lastQuery = query;
    m_lastInstalledOnly = installedOnly;
    m_results.clear();
    m_byName.clear();
    m_truncated = false;
    emit resultsChanged();
    if (query.size() < 2 && !installedOnly) {
        m_message = QStringLiteral("Type at least two characters to search.");
        m_error.clear();
        emit changed();
        return;
    }
    start(Searching, QStringLiteral("Searching…"),
          query.size() < 2 ? QStringList() : query.split(QLatin1Char(' ')), installedOnly);
}

void PackagesClient::showDetails(const QString& id) {
    if (!available() || busy() || id.isEmpty())
        return;
    m_details.clear();
    for (const QVariant& v : std::as_const(m_results)) {
        const QVariantMap row = v.toMap();
        if (row.value(QStringLiteral("id")).toString() == id) {
            m_details = row;
            break;
        }
    }
    emit detailsChanged();
    start(Details, QString(), {id});
}

void PackagesClient::install(const QString& id) {
    if (!available() || busy() || id.isEmpty())
        return;
    m_pendingId = id;
    start(Installing, QStringLiteral("Installing %1…").arg(idParts(id).at(0)), {id});
}

void PackagesClient::remove(const QString& id) {
    if (!available() || busy() || id.isEmpty())
        return;
    m_pendingId = id;
    start(Removing, QStringLiteral("Removing %1…").arg(idParts(id).at(0)), {id});
}

void PackagesClient::start(Phase phase, const QString& message, const QStringList& arguments,
                           bool installedOnly) {
    m_phase = phase;
    m_message = message;
    m_error.clear();
    m_percentage = -1;
    emit changed();
    submit(phase, arguments, installedOnly);
}

void PackagesClient::package(bool installed, const QString& id, const QString& summary) {
    if (m_phase != Searching)
        return;
    const QStringList parts = idParts(id);
    const QString key = parts.at(0) + QLatin1Char(':') + parts.at(2);
    // apt reports an installed package and its newer candidate separately:
    // keep one row per name:arch, marked installed if either is.
    if (auto it = m_byName.constFind(key); it != m_byName.cend()) {
        QVariantMap row = m_results.at(*it).toMap();
        if (installed) {
            row.insert(QStringLiteral("installed"), true);
            row.insert(QStringLiteral("id"), id);
            row.insert(QStringLiteral("version"), parts.at(1));
        }
        m_results[*it] = row;
        return;
    }
    if (m_results.size() >= ResultLimit) {
        m_truncated = true;
        return;
    }
    m_byName.insert(key, int(m_results.size()));
    m_results.append(QVariantMap{
        {QStringLiteral("id"), id},
        {QStringLiteral("name"), parts.at(0)},
        {QStringLiteral("version"), parts.at(1)},
        {QStringLiteral("arch"), parts.at(2)},
        {QStringLiteral("summary"), summary},
        {QStringLiteral("installed"), installed},
    });
}

void PackagesClient::detail(const QString& id, const QString& description, const QString& url,
                            const QString& license, qulonglong size) {
    if (m_phase != Details)
        return;
    if (m_details.isEmpty()) {
        const QStringList parts = idParts(id);
        m_details.insert(QStringLiteral("id"), id);
        m_details.insert(QStringLiteral("name"), parts.at(0));
        m_details.insert(QStringLiteral("version"), parts.at(1));
        m_details.insert(QStringLiteral("arch"), parts.at(2));
    }
    m_details.insert(QStringLiteral("description"), description);
    m_details.insert(QStringLiteral("url"), url);
    m_details.insert(QStringLiteral("license"), license);
    m_details.insert(QStringLiteral("size"), size);
    emit detailsChanged();
}

void PackagesClient::progress(uint percentage) {
    m_percentage = percentage <= 100 ? int(percentage) : -1;
    emit changed();
}

void PackagesClient::error(const QString& text) {
    m_error = text;
    emit changed();
}

void PackagesClient::finished(bool success) {
    const Phase phase = m_phase;
    m_phase = Idle;
    m_percentage = -1;
    if (!success || !m_error.isEmpty()) {
        m_notice.clear();
        if (m_error.isEmpty())
            m_error = QStringLiteral("The PackageKit transaction did not complete.");
        m_message.clear();
        emit changed();
        return;
    }
    switch (phase) {
    case Searching:
        std::sort(m_results.begin(), m_results.end(), [](const QVariant& a, const QVariant& b) {
            return a.toMap().value(QStringLiteral("name")).toString()
                   < b.toMap().value(QStringLiteral("name")).toString();
        });
        m_byName.clear();
        if (m_results.isEmpty())
            m_message = QStringLiteral("No packages found.");
        else if (m_truncated)
            m_message = QStringLiteral("Showing the first %1 packages; refine the search.").arg(ResultLimit);
        else if (m_results.size() == 1)
            m_message = QStringLiteral("1 package.");
        else
            m_message = QStringLiteral("%1 packages.").arg(m_results.size());
        if (!m_notice.isEmpty())
            m_message = m_notice + QLatin1Char(' ') + m_message;
        m_notice.clear();
        emit resultsChanged();
        break;
    case Installing:
    case Removing: {
        const QString name = idParts(m_pendingId).at(0);
        m_pendingId.clear();
        m_notice = phase == Installing ? QStringLiteral("%1 installed.").arg(name)
                                       : QStringLiteral("%1 removed.").arg(name);
        m_message = m_notice;
        emit changed();
        // Refresh the list so the installed marks are right; the notice is
        // put in front of its result message.
        search(m_lastQuery, m_lastInstalledOnly);
        return;
    }
    case Details:
        m_message.clear();
        break;
    case Idle:
        break;
    }
    emit changed();
}

#ifdef SKEW_HAVE_PACKAGEKIT

void PackagesClient::submit(Phase phase, const QStringList& arguments, bool installedOnly) {
    // PackageKitQt starts asynchronously and disposes each transaction after finished.
    Transaction* tx = nullptr;
    const Transaction::Filters base = Transaction::FilterArch | Transaction::FilterNotSource;
    switch (phase) {
    case Searching:
        if (installedOnly && arguments.isEmpty())
            tx = Daemon::getPackages(base | Transaction::FilterInstalled);
        else
            tx = Daemon::searchNames(arguments, installedOnly ? base | Transaction::FilterInstalled
                                                              : base | Transaction::FilterNewest);
        break;
    case Details: tx = Daemon::getDetails(arguments.value(0)); break;
    case Installing:
        tx = Daemon::installPackage(arguments.value(0), Transaction::TransactionFlagOnlyTrusted);
        break;
    case Removing:
        tx = Daemon::removePackage(arguments.value(0), /*allowDeps*/ false, /*autoremove*/ true,
                                   Transaction::TransactionFlagOnlyTrusted);
        break;
    case Idle: return;
    }
    // User-initiated transactions may need a prompt from the session's polkit agent.
    auto hints = Daemon::hints();
    hints.removeAll(QStringLiteral("interactive=false"));
    if (!hints.contains(QStringLiteral("interactive=true")))
        hints.append(QStringLiteral("interactive=true"));
    tx->setHints(hints);
    connect(tx, &Transaction::package, this, [this](Transaction::Info info, const QString& id,
                                                    const QString& summary) {
        package((info & 0xffff) == Transaction::InfoInstalled, id, summary);
    });
    connect(tx, &Transaction::details, this, [this](const PackageKit::Details& d) {
        detail(d.packageId(), d.description(), d.url(), d.license(), d.size());
    });
    if (phase == Installing || phase == Removing)
        connect(tx, &Transaction::percentageChanged, this, [this, tx] { progress(tx->percentage()); });
    connect(tx, &Transaction::errorCode, this, [this](Transaction::Error code, const QString& details) {
        QString text = details.trimmed();
        if (text.isEmpty())
            text = code == Transaction::ErrorNotAuthorized ? QStringLiteral("Permission denied.")
                                                           : QStringLiteral("PackageKit error %1.").arg(code);
        error(text);
    });
    connect(tx, &Transaction::finished, this, [this, tx](Transaction::Exit status) {
        tx->disconnect(this);
        if (status == Transaction::ExitCancelled && m_error.isEmpty())
            m_error = QStringLiteral("The operation was cancelled.");
        finished(status == Transaction::ExitSuccess);
    });
}

#else
void PackagesClient::submit(Phase, const QStringList&, bool) {}
#endif
