#pragma once

#include <QAbstractListModel>
#include <QHash>
#include <QString>
#include <QVector>
#include <cstdint>

#include "DesktopEntryScanner.h"

struct DockWindowEntry {
    uint32_t id = 0;
    QString appId;
    QString title;
    bool focused = false;
};

class DockAppsModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)

public:
    enum Role {
        AppIdRole = Qt::UserRole + 1,
        NameRole,
        GlyphRole,
        ExecRole,
        RunningRole,
        FocusedRole,
        WindowCountRole,
        FirstWindowIdRole,
        IsSettingsRole,
    };
    Q_ENUM(Role)

    explicit DockAppsModel(QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    QHash<int, QByteArray> roleNames() const override;

    int count() const;

    void updateWindows(const QVector<DockWindowEntry>& windows);
    Q_INVOKABLE void trigger(int row);

signals:
    void activateWindowRequested(uint32_t id);
    void openSettingsRequested();
    void spawnRequested(const QString& exec);
    void countChanged();

private:
    struct DockItem {
        QString appId;
        QString name;
        QString glyph;
        QString exec;
        bool running = false;
        bool focused = false;
        int windowCount = 0;
        uint32_t firstWindowId = 0;
        bool isSettings = false;
    };

    void rebuildItems();

    QHash<QString, DesktopEntry> m_desktopLookup;
    QVector<DockWindowEntry> m_windows;
    QVector<DockItem> m_items;
};
