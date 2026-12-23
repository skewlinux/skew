#pragma once

#include <QObject>
#include <QString>
#include <QVariant>
#include <QVariantMap>
#include <functional>

class QDBusPendingCall;

// Client of org.skewlinux.Settings1 (skew-settingsd): desktop settings from
// compositor.toml as one `values` map keyed by dotted name ("general.mode").
// Like ThemeClient, the page shows what the service reports (Changed), never
// what was merely clicked.
class SettingsClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool available READ available NOTIFY availableChanged)
    Q_PROPERTY(QString lastError READ lastError NOTIFY lastErrorChanged)
    Q_PROPERTY(QVariantMap values READ values NOTIFY valuesChanged)

public:
    explicit SettingsClient(QObject* parent = nullptr);
    void start();

    bool available() const { return m_available; }
    QString lastError() const { return m_lastError; }
    QVariantMap values() const { return m_values; }

    // Numbers from QML arrive as doubles; the service accepts a whole double
    // for integer settings, so no per-key typing is needed here.
    Q_INVOKABLE void set(const QString& key, const QVariant& value);

signals:
    void availableChanged();
    void lastErrorChanged();
    void valuesChanged();

private slots:
    void onChanged(const QVariantMap& values);

private:
    void watch(const QDBusPendingCall& pending, const std::function<void(const QDBusPendingCall&)>& onOk);
    void setError(const QString& error);

    QVariantMap m_values;
    QString m_lastError;
    bool m_available = false;
};
