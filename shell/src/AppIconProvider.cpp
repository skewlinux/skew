#include "AppIconProvider.h"
#include "DesktopEntryScanner.h"

#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QSettings>
#include <QStandardPaths>
#include <QUrl>

namespace {

// Without a platform theme Qt only knows hicolor: take the user's GTK icon
// theme, and keep Adwaita for the generic application icon.
QString userIconTheme()
{
    const QStringList files = {
        QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation)
            + QStringLiteral("/gtk-3.0/settings.ini"),
        QStringLiteral("/etc/gtk-3.0/settings.ini"),
    };
    for (const QString& path : files) {
        if (!QFileInfo::exists(path)) {
            continue;
        }
        const QSettings ini(path, QSettings::IniFormat);
        const QString theme = ini.value(QStringLiteral("Settings/gtk-icon-theme-name")).toString();
        if (!theme.isEmpty()) {
            return theme;
        }
    }
    return {};
}

QIcon iconNamed(const QString& name)
{
    if (QDir::isAbsolutePath(name)) {
        return QFileInfo::exists(name) ? QIcon(name) : QIcon();
    }
    if (name.contains(QLatin1Char('/'))) {
        return {};
    }
    QIcon icon = QIcon::fromTheme(name);
    if (icon.isNull()) {
        icon = QIcon::fromTheme(name.toLower());
    }
    return icon;
}

} // namespace

AppIconProvider::AppIconProvider() : QQuickImageProvider(QQuickImageProvider::Image)
{
    const QString theme = userIconTheme();
    if (!theme.isEmpty()) {
        QIcon::setThemeName(theme);
    }
    QIcon::setFallbackThemeName(QStringLiteral("Adwaita"));
    m_themeDirectory = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation)
        + QStringLiteral("/icons/Skew");
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this]() {
        watchTheme();
        // A first export may have selected Skew since the provider started.
        // Changing the name also invalidates Qt's cached icon engines.
        const QString current = QIcon::themeName();
        const QString configured = userIconTheme();
        const QString theme = configured.isEmpty() ? current : configured;
        if (theme == current) {
            QIcon::setThemeName(QStringLiteral("__skew_icon_refresh__"));
        }
        QIcon::setThemeName(theme);
        ++m_revision;
        emit iconsChanged();
    });
    watchTheme();
}

void AppIconProvider::watchTheme()
{
    for (;;) {
        // Unlike QDir::cdUp(), a lexical walk can cross missing directories.
        QString path = m_themeDirectory;
        while (!QDir(path).exists()) {
            const QString parent = QFileInfo(path).absolutePath();
            if (parent == path) {
                return;
            }
            path = parent;
        }

        const QStringList watched = m_watcher.directories();
        if (!watched.contains(path)) {
            if (!m_watcher.addPath(path)) {
                return;
            }
            // Recheck after arming the watch: more directories may have
            // appeared between finding this ancestor and watching it.
            continue;
        }
        for (const QString& old : watched) {
            if (old != path) {
                m_watcher.removePath(old);
            }
        }
        return;
    }
}

QImage AppIconProvider::requestImage(const QString& id, QSize* size, const QSize& requestedSize)
{
    const QString appId = QUrl::fromPercentEncoding(id.section(QLatin1Char('?'), 0, 0).toUtf8());
    const QString declared = desktopIconName(appId);
    // An app_id comes from the client: only a desktop file may name a path.
    QIcon icon;
    if (!declared.isEmpty()) {
        icon = iconNamed(declared);
    } else if (!appId.contains(QLatin1Char('/'))) {
        icon = iconNamed(appId);
    }
    if (icon.isNull()) {
        icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
    }
    const QSize wanted = requestedSize.width() > 0 && requestedSize.height() > 0 ? requestedSize
                                                                                 : QSize(32, 32);
    const QImage image = icon.pixmap(wanted, 1.0).toImage();
    if (size) {
        *size = image.size();
    }
    return image;
}
