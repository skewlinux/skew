#include "NotificationServer.h"

#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QRegularExpression>
#include <QTimer>
#include <QtGlobal>

namespace {
// Spec: -1 = server default. Critical notifications stay until dismissed.
constexpr int kDefaultTimeoutMs = 6000;
// Bounded so a misbehaving client can't fill the screen or the memory.
constexpr int kMaxVisible = 5;
constexpr int kMaxText = 2000;

// The spec allows a small HTML subset in bodies; popups render plain text, so
// tags are stripped and the common entities decoded rather than interpreted.
QString plainText(QString s) {
    s.truncate(kMaxText);
    static const QRegularExpression tags(QStringLiteral("<[^>]*>"));
    s.remove(tags);
    s.replace(QStringLiteral("&lt;"), QStringLiteral("<"))
        .replace(QStringLiteral("&gt;"), QStringLiteral(">"))
        .replace(QStringLiteral("&quot;"), QStringLiteral("\""))
        .replace(QStringLiteral("&apos;"), QStringLiteral("'"))
        .replace(QStringLiteral("&amp;"), QStringLiteral("&"));
    return s.trimmed();
}
// Expiry runs inside the timer's own timeout signal, so the timer must not be
// deleted synchronously there.
void retire(QTimer* timer) {
    if (timer) {
        timer->stop();
        timer->deleteLater();
    }
}
}  // namespace

NotificationServer::NotificationServer(QObject* parent) : QAbstractListModel(parent) {}

bool NotificationServer::start() {
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        qWarning() << "skew-shell: no session bus; notifications disabled";
        return false;
    }
    if (!bus.registerObject(QStringLiteral("/org/freedesktop/Notifications"), this,
                            QDBusConnection::ExportScriptableSlots | QDBusConnection::ExportScriptableSignals)) {
        qWarning() << "skew-shell: cannot export the notifications object";
        return false;
    }
    if (!bus.registerService(QStringLiteral("org.freedesktop.Notifications"))) {
        qWarning() << "skew-shell: org.freedesktop.Notifications is owned by another daemon;"
                   << "leaving notifications to it";
        bus.unregisterObject(QStringLiteral("/org/freedesktop/Notifications"));
        return false;
    }
    return true;
}

QStringList NotificationServer::GetCapabilities() {
    // No icons/images yet (planned); bodies are shown as plain text.
    return {QStringLiteral("body"), QStringLiteral("actions")};
}

QString NotificationServer::GetServerInformation(QString& vendor, QString& version, QString& specVersion) {
    vendor = QStringLiteral("Skew Linux");
    version = QStringLiteral("0.6");
    specVersion = QStringLiteral("1.2");
    return QStringLiteral("Skew Shell");
}

uint NotificationServer::Notify(const QString& appName, uint replacesId, const QString&, const QString& summary,
                                const QString& body, const QStringList& actions, const QVariantMap& hints,
                                int expireTimeout) {
    Item item;
    item.appName = plainText(appName);
    item.summary = plainText(summary);
    item.body = plainText(body);
    // actions = [key, label, key, label, ...]
    for (int i = 0; i + 1 < actions.size() && item.actions.size() < 3; i += 2) {
        item.actions.append(QVariantMap{{QStringLiteral("key"), actions[i]},
                                        {QStringLiteral("label"), plainText(actions[i + 1])}});
    }
    if (hints.contains(QStringLiteral("urgency"))) {
        item.urgency = qBound(0, hints.value(QStringLiteral("urgency")).toInt(), 2);
    }

    const int existing = replacesId ? indexOf(replacesId) : -1;
    item.id = existing >= 0 ? replacesId : m_nextId++;
    if (m_nextId == 0) {
        m_nextId = 1;  // 0 is reserved by the spec
    }

    int timeout = expireTimeout < 0 ? kDefaultTimeoutMs : expireTimeout;
    if (expireTimeout < 0 && item.urgency == 2) {
        timeout = 0;
    }
    if (timeout > 0) {
        item.timer = new QTimer(this);
        item.timer->setSingleShot(true);
        const uint id = item.id;
        connect(item.timer, &QTimer::timeout, this, [this, id] { remove(id, Expired); });
        item.timer->start(timeout);
    }

    if (existing >= 0) {
        retire(m_items[existing].timer);
        m_items[existing] = item;
        emit dataChanged(index(existing), index(existing));
    } else {
        // Newest on top; drop the oldest beyond the limit.
        beginInsertRows(QModelIndex(), 0, 0);
        m_items.prepend(item);
        endInsertRows();
        while (m_items.size() > kMaxVisible) {
            remove(m_items.last().id, Expired);
        }
        emit countChanged();
    }
    return item.id;
}

void NotificationServer::CloseNotification(uint id) {
    remove(id, ClosedByCall);
}

void NotificationServer::dismiss(uint id) {
    remove(id, Dismissed);
}

void NotificationServer::invokeAction(uint id, const QString& key) {
    if (indexOf(id) < 0) {
        return;
    }
    emit ActionInvoked(id, key);
    // Spec: the server closes the notification after an action unless the
    // client asked for "resident"; residency isn't supported, so close it.
    remove(id, Dismissed);
}

int NotificationServer::indexOf(uint id) const {
    for (int i = 0; i < m_items.size(); ++i) {
        if (m_items[i].id == id) {
            return i;
        }
    }
    return -1;
}

void NotificationServer::remove(uint id, CloseReason reason) {
    const int i = indexOf(id);
    if (i < 0) {
        return;
    }
    beginRemoveRows(QModelIndex(), i, i);
    retire(m_items[i].timer);
    m_items.removeAt(i);
    endRemoveRows();
    emit countChanged();
    emit NotificationClosed(id, reason);
}

int NotificationServer::rowCount(const QModelIndex& parent) const {
    return parent.isValid() ? 0 : m_items.size();
}

QVariant NotificationServer::data(const QModelIndex& index, int role) const {
    if (!index.isValid() || index.row() >= m_items.size()) {
        return {};
    }
    const Item& it = m_items[index.row()];
    switch (role) {
    case IdRole: return it.id;
    case AppNameRole: return it.appName;
    case SummaryRole: return it.summary;
    case BodyRole: return it.body;
    case ActionsRole: return it.actions;
    case UrgencyRole: return it.urgency;
    }
    return {};
}

QHash<int, QByteArray> NotificationServer::roleNames() const {
    return {{IdRole, "notificationId"}, {AppNameRole, "appName"}, {SummaryRole, "summary"},
            {BodyRole, "body"}, {ActionsRole, "actions"}, {UrgencyRole, "urgency"}};
}
