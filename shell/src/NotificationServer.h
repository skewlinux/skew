#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QStringList>
#include <QVariantMap>
#include <QVector>

class QTimer;

// org.freedesktop.Notifications server (Desktop Notifications Specification
// 1.2), so notify-send, browsers, Steam etc. show Skew popups. It is also the
// list model the popup QML draws. Owned by skew-shell; if another daemon
// already owns the name, Skew stays out of the way (start() returns false).
class NotificationServer : public QAbstractListModel {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.Notifications")
    Q_PROPERTY(int count READ count NOTIFY countChanged)

public:
    enum Role { IdRole = Qt::UserRole + 1, AppNameRole, SummaryRole, BodyRole, ActionsRole, UrgencyRole };
    // Close reasons from the spec.
    enum CloseReason : uint { Expired = 1, Dismissed = 2, ClosedByCall = 3 };

    explicit NotificationServer(QObject* parent = nullptr);
    bool start();

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    int count() const { return m_items.size(); }

    // From the popups.
    Q_INVOKABLE void dismiss(uint id);
    Q_INVOKABLE void invokeAction(uint id, const QString& key);

public slots:
    // D-Bus methods (exported as scriptable slots).
    Q_SCRIPTABLE QStringList GetCapabilities();
    Q_SCRIPTABLE uint Notify(const QString& appName, uint replacesId, const QString& appIcon, const QString& summary,
                             const QString& body, const QStringList& actions, const QVariantMap& hints,
                             int expireTimeout);
    Q_SCRIPTABLE void CloseNotification(uint id);
    Q_SCRIPTABLE QString GetServerInformation(QString& vendor, QString& version, QString& specVersion);

signals:
    Q_SCRIPTABLE void NotificationClosed(uint id, uint reason);
    Q_SCRIPTABLE void ActionInvoked(uint id, const QString& actionKey);
    void countChanged();

private:
    struct Item {
        uint id = 0;
        QString appName;
        QString summary;
        QString body;
        QVariantList actions;  // [{key, label}]
        int urgency = 1;       // 0 low, 1 normal, 2 critical
        QTimer* timer = nullptr;
    };
    int indexOf(uint id) const;
    void remove(uint id, CloseReason reason);

    QVector<Item> m_items;
    uint m_nextId = 1;
};
