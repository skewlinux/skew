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
void useUserIconTheme()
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
            QIcon::setThemeName(theme);
            break;
        }
    }
    QIcon::setFallbackThemeName(QStringLiteral("Adwaita"));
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
    useUserIconTheme();
    m_themeDirectory = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation)
        + QStringLiteral("/icons/Skew");
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this]() {
        watchTheme();
        // Changing the name invalidates Qt's icon-engine pixmap cache. Skew
        // writes index.theme last, after atomically replacing the SVG files.
        const QString theme = QIcon::themeName();
        QIcon::setThemeName(QStringLiteral("__skew_icon_refresh__"));
        QIcon::setThemeName(theme);
        ++m_revision;
        emit iconsChanged();
    });
    watchTheme();
}

void AppIconProvider::watchTheme()
{
    // Watch the nearest existing parent until Skew's theme directory appears.
    QDir dir(m_themeDirectory);
    while (!dir.exists() && dir.cdUp()) {}
    const QString path = dir.absolutePath();
    const QStringList previous = m_watcher.directories();
    if (!previous.contains(path) && !m_watcher.addPath(path)) {
        return;
    }
    for (const QString& old : previous) {
        if (old != path) {
            m_watcher.removePath(old);
        }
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
