#pragma once

#include <QAbstractListModel>
#include <QString>
#include <QVector>

class SessionActions;

class SearchModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(QString query READ query WRITE setQuery NOTIFY queryChanged)
    Q_PROPERTY(QString categoryFilter READ categoryFilter WRITE setCategoryFilter NOTIFY categoryFilterChanged)
    Q_PROPERTY(int selectedIndex READ selectedIndex WRITE setSelectedIndex NOTIFY selectedIndexChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)

public:
    enum Role {
        IdRole = Qt::UserRole + 1,
        NameRole,
        SubtitleRole,
        CategoryRole,
        BadgeRole,
        GlyphRole,
        ActionIdRole,
        // Same as IdRole: QML cannot name a delegate property `id`.
        ItemIdRole,
    };
    Q_ENUM(Role)

    explicit SearchModel(SessionActions* sessionActions, QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString query() const;
    void setQuery(const QString& query);

    QString categoryFilter() const;
    void setCategoryFilter(const QString& categoryFilter);

    int selectedIndex() const;
    void setSelectedIndex(int selectedIndex);

    int count() const;

    Q_INVOKABLE void reload();
    Q_INVOKABLE bool activate(int row);
    Q_INVOKABLE void moveSelection(int delta);

signals:
    void queryChanged();
    void categoryFilterChanged();
    void selectedIndexChanged();
    void countChanged();
    void modeRequested(const QString& mode);
    void spawnRequested(const QString& command);

private:
    struct Entry {
        QString id;
        QString name;
        QString subtitle;
        QString category;
        QString badge;
        QString glyph;
        QString actionId;
        QString keywords;
        QString exec;
        bool builtIn = false;
    };

    void rebuildAllEntries();
    void updateFilter();
    int scoreEntry(const Entry& entry, const QString& lowerQuery) const;

    SessionActions* m_sessionActions = nullptr;
    QVector<Entry> m_allEntries;
    QVector<Entry> m_filtered;
    QString m_query;
    QString m_categoryFilter = QStringLiteral("all");
    int m_selectedIndex = -1;
};
