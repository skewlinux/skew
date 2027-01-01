#pragma once

#include <QFileSystemWatcher>
#include <QObject>
#include <QQuickImageProvider>

// "image://appicon/<app_id>": the icon of the application behind a window.
// Resolves app_id -> desktop file Icon= the way the compositor's title bars do
// (compositor/src/icons.rs), then loads it from the icon theme. Falls back to
// the generic application icon; fails (the QML draws a placeholder) without one.
class AppIconProvider : public QQuickImageProvider {
    Q_OBJECT
    Q_PROPERTY(qulonglong revision READ revision NOTIFY iconsChanged)
public:
    AppIconProvider();

    qulonglong revision() const { return m_revision; }
    QImage requestImage(const QString& id, QSize* size, const QSize& requestedSize) override;

signals:
    void iconsChanged();

private:
    void watchTheme();
    QFileSystemWatcher m_watcher;
    QString m_themeDirectory;
    qulonglong m_revision = 0;
};
