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
        QStringLiteral("/etc/xdg/skew/gtk-3.0/settings.ini"),
        QStringLiteral("/etc/gtk-3.0/settings.ini"),
    };
    // Skew's generated icon theme (M11) unless a settings file names another.
    QIcon::setThemeName(QStringLiteral("Skew"));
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
}

QImage AppIconProvider::requestImage(const QString& id, QSize* size, const QSize& requestedSize)
{
    const QString appId = QUrl::fromPercentEncoding(id.toUtf8());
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
