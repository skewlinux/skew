#include "SettingsClient.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>

namespace {
const QString kService = QStringLiteral("org.skewlinux.Settings1");
const QString kPath = QStringLiteral("/org/skewlinux/Settings1");
const QString kInterface = QStringLiteral("org.skewlinux.Settings1");
}  // namespace

SettingsClient::SettingsClient(QObject* parent) : QObject(parent) {
    QDBusConnection::sessionBus().connect(kService, kPath, kInterface, QStringLiteral("Changed"), this,
                                          SLOT(onChanged(QVariantMap)));
}

void SettingsClient::start() {
    auto msg = QDBusMessage::createMethodCall(kService, kPath, kInterface, QStringLiteral("GetAll"));
    watch(QDBusConnection::sessionBus().asyncCall(msg), [this](const QDBusPendingCall& call) {
        onChanged(QDBusPendingReply<QVariantMap>(call).value());
    });
}

void SettingsClient::set(const QString& key, const QVariant& value) {
    auto msg = QDBusMessage::createMethodCall(kService, kPath, kInterface, QStringLiteral("Set"));
    msg << key << QVariant::fromValue(QDBusVariant(value));
    watch(QDBusConnection::sessionBus().asyncCall(msg), [](const QDBusPendingCall&) {});
}

void SettingsClient::watch(const QDBusPendingCall& pending, const std::function<void(const QDBusPendingCall&)>& onOk) {
    auto* watcher = new QDBusPendingCallWatcher(pending, this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, onOk](QDBusPendingCallWatcher* w) {
        w->deleteLater();
        if (w->isError()) {
            const QDBusError err = w->error();
            setError(err.message().isEmpty() ? err.name() : err.message());
            if (err.type() == QDBusError::ServiceUnknown && m_available) {
                m_available = false;
                emit availableChanged();
            }
            return;
        }
        setError(QString());
        onOk(*w);
    });
}

void SettingsClient::onChanged(const QVariantMap& values) {
    m_values = values;
    if (!m_available) {
        m_available = true;
        emit availableChanged();
    }
    emit valuesChanged();
}

void SettingsClient::setError(const QString& error) {
    if (error != m_lastError) {
        m_lastError = error;
        emit lastErrorChanged();
    }
}
