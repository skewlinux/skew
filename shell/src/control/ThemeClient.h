#pragma once

#include <QHash>
#include <functional>
#include <QObject>
#include <QString>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>

class FormaTokens;
class QDBusPendingCall;

// Client of org.skewlinux.Theme1 (skew-themed serve, docs/ARCHITECTURE.md §2).
// Mirrors the service's properties for QML, forwards changes to it, and feeds
// the resolved colour roles into FormaTokens so Skew Control draws with the
// desktop's exact colours. Calls are asynchronous: the UI never blocks on the
// bus, and state only changes when the service announces it (PropertiesChanged),
// so what the page shows is what was actually saved.
class ThemeClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool available READ available NOTIFY availableChanged)
    Q_PROPERTY(QString lastError READ lastError NOTIFY lastErrorChanged)
    Q_PROPERTY(QString name READ name NOTIFY themeChanged)
    Q_PROPERTY(QString mode READ mode NOTIFY themeChanged)
    Q_PROPERTY(QString appearance READ appearance NOTIFY themeChanged)
    Q_PROPERTY(QString variant READ variant NOTIFY themeChanged)
    Q_PROPERTY(QString seed READ seed NOTIFY themeChanged)
    Q_PROPERTY(QString wallpaper READ wallpaper NOTIFY themeChanged)
    Q_PROPERTY(double roundness READ roundness NOTIFY themeChanged)
    Q_PROPERTY(QString motion READ motion NOTIFY themeChanged)
    Q_PROPERTY(QVariantList wallpapers READ wallpapers NOTIFY wallpapersChanged)

public:
    explicit ThemeClient(FormaTokens* tokens, QObject* parent = nullptr);

    // Reads the current theme and the wallpaper list (activates the service).
    void start();

    bool available() const { return m_available; }
    QString lastError() const { return m_lastError; }
    QString name() const { return m_props.value(QStringLiteral("Name")).toString(); }
    QString mode() const { return m_props.value(QStringLiteral("Mode")).toString(); }
    QString appearance() const { return m_props.value(QStringLiteral("Appearance")).toString(); }
    QString variant() const { return m_props.value(QStringLiteral("Variant")).toString(); }
    QString seed() const { return m_props.value(QStringLiteral("Seed")).toString(); }
    QString wallpaper() const { return m_props.value(QStringLiteral("Wallpaper")).toString(); }
    double roundness() const { return m_props.value(QStringLiteral("Roundness"), 1.0).toDouble(); }
    QString motion() const { return m_props.value(QStringLiteral("Motion")).toString(); }
    QVariantList wallpapers() const { return m_wallpapers; }

    Q_INVOKABLE void setWallpaper(const QString& path, const QString& appearance);
    Q_INVOKABLE void setColor(const QString& hex);
    Q_INVOKABLE void setAppearance(const QString& appearance);
    Q_INVOKABLE void setVariant(const QString& variant);
    Q_INVOKABLE void setRoundness(double roundness);
    Q_INVOKABLE void setMotion(const QString& motion);
    Q_INVOKABLE void reset();
    Q_INVOKABLE QUrl fileUrl(const QString& path) const;

signals:
    void availableChanged();
    void lastErrorChanged();
    void themeChanged();
    void wallpapersChanged();

private slots:
    void onPropertiesChanged(const QString& interface, const QVariantMap& changed, const QStringList& invalidated);

private:
    void call(const QString& method, const QVariantList& args);
    void watch(const QDBusPendingCall& pending, const std::function<void(const QDBusPendingCall&)>& onOk);
    void applyProperties(const QVariantMap& props);
    void setError(const QString& error);
    void setAvailable(bool available);

    FormaTokens* m_tokens = nullptr;
    QVariantMap m_props;
    QVariantList m_wallpapers;
    QString m_lastError;
    bool m_available = false;
};
