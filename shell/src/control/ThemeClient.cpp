#include "ThemeClient.h"

#include "FormaTokens.h"

#include <QColor>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QMap>

namespace {
const QString kService = QStringLiteral("org.skewlinux.Theme1");
const QString kPath = QStringLiteral("/org/skewlinux/Theme1");
const QString kInterface = QStringLiteral("org.skewlinux.Theme1");
const QString kProperties = QStringLiteral("org.freedesktop.DBus.Properties");

// a{ss} arrives as a QDBusArgument inside the variant.
QHash<QString, QColor> toColors(const QVariant& v) {
    QHash<QString, QColor> out;
    QMap<QString, QString> map;
    if (v.canConvert<QDBusArgument>()) {
        v.value<QDBusArgument>() >> map;
    }
    for (auto it = map.cbegin(); it != map.cend(); ++it) {
        const QColor c(it.value());
        if (c.isValid()) {
            out.insert(it.key(), c);
        }
    }
    return out;
}
}  // namespace

ThemeClient::ThemeClient(FormaTokens* tokens, QObject* parent) : QObject(parent), m_tokens(tokens) {
    QDBusConnection::sessionBus().connect(
        kService, kPath, kProperties, QStringLiteral("PropertiesChanged"), this,
        SLOT(onPropertiesChanged(QString, QVariantMap, QStringList)));
}

void ThemeClient::start() {
    if (!QDBusConnection::sessionBus().isConnected()) {
        setError(QStringLiteral("No session bus: Skew Control needs D-Bus to reach the theme service."));
        return;
    }
    auto getAll = QDBusMessage::createMethodCall(kService, kPath, kProperties, QStringLiteral("GetAll"));
    getAll << kInterface;
    watch(QDBusConnection::sessionBus().asyncCall(getAll), [this](const QDBusPendingCall& call) {
        QDBusPendingReply<QVariantMap> reply = call;
        applyProperties(reply.value());
        setAvailable(true);
    });
    auto list = QDBusMessage::createMethodCall(kService, kPath, kInterface, QStringLiteral("Wallpapers"));
    watch(QDBusConnection::sessionBus().asyncCall(list), [this](const QDBusPendingCall& call) {
        // a(sss): path, name, palette appearance.
        const QDBusMessage msg = QDBusPendingReply<>(call).reply();
        const QDBusArgument arg = msg.arguments().value(0).value<QDBusArgument>();
        QVariantList items;
        arg.beginArray();
        while (!arg.atEnd()) {
            QString path, name, appearance;
            arg.beginStructure();
            arg >> path >> name >> appearance;
            arg.endStructure();
            items.append(QVariantMap{
                {QStringLiteral("path"), path},
                {QStringLiteral("name"), name},
                {QStringLiteral("appearance"), appearance},
            });
        }
        arg.endArray();
        m_wallpapers = items;
        emit wallpapersChanged();
    });
}

void ThemeClient::watch(const QDBusPendingCall& pending, const std::function<void(const QDBusPendingCall&)>& onOk) {
    auto* watcher = new QDBusPendingCallWatcher(pending, this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, onOk](QDBusPendingCallWatcher* w) {
        w->deleteLater();
        if (w->isError()) {
            const QDBusError err = w->error();
            // InvalidArgs carries the service's own explanation (e.g. a range).
            setError(err.message().isEmpty() ? err.name() : err.message());
            if (err.type() == QDBusError::ServiceUnknown || err.type() == QDBusError::NoReply) {
                setAvailable(false);
            }
            return;
        }
        setError(QString());
        onOk(*w);
    });
}

void ThemeClient::call(const QString& method, const QVariantList& args) {
    auto msg = QDBusMessage::createMethodCall(kService, kPath, kInterface, method);
    msg.setArguments(args);
    // Success needs no handling: the service announces the new state itself.
    watch(QDBusConnection::sessionBus().asyncCall(msg), [](const QDBusPendingCall&) {});
}

void ThemeClient::setWallpaper(const QString& path, const QString& appearance) {
    call(QStringLiteral("SetWallpaper"), {path, appearance});
}
void ThemeClient::setColor(const QString& hex) { call(QStringLiteral("SetColor"), {hex}); }
void ThemeClient::setAppearance(const QString& appearance) { call(QStringLiteral("SetAppearance"), {appearance}); }
void ThemeClient::setVariant(const QString& variant) { call(QStringLiteral("SetVariant"), {variant}); }
void ThemeClient::setRoundness(double roundness) { call(QStringLiteral("SetRoundness"), {roundness}); }
void ThemeClient::setMotion(const QString& motion) { call(QStringLiteral("SetMotion"), {motion}); }
void ThemeClient::reset() { call(QStringLiteral("Reset"), {}); }

QUrl ThemeClient::fileUrl(const QString& path) const {
    // fromLocalFile percent-encodes, so names with spaces or '#' load.
    return path.isEmpty() ? QUrl() : QUrl::fromLocalFile(path);
}

void ThemeClient::onPropertiesChanged(const QString& interface, const QVariantMap& changed, const QStringList&) {
    if (interface == kInterface) {
        applyProperties(changed);
        setAvailable(true);
    }
}

void ThemeClient::applyProperties(const QVariantMap& props) {
    for (auto it = props.cbegin(); it != props.cend(); ++it) {
        m_props.insert(it.key(), it.value());
    }
    if (m_tokens && props.contains(QStringLiteral("Colors"))) {
        m_tokens->applyRemoteTheme(name(), appearance() != QStringLiteral("light"), roundness(), motion(),
                                   toColors(props.value(QStringLiteral("Colors"))));
    }
    emit themeChanged();
}

void ThemeClient::setError(const QString& error) {
    if (error != m_lastError) {
        m_lastError = error;
        emit lastErrorChanged();
    }
}

void ThemeClient::setAvailable(bool available) {
    if (available != m_available) {
        m_available = available;
        emit availableChanged();
    }
}
