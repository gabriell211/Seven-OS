#pragma once

#include <QAbstractListModel>
#include <QFileInfoList>
#include <QString>
#include <QStringList>

class FileModel final : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QString currentPath READ currentPath NOTIFY currentPathChanged)
    Q_PROPERTY(bool canGoBack READ canGoBack NOTIFY currentPathChanged)
    Q_PROPERTY(bool canGoForward READ canGoForward NOTIFY currentPathChanged)
    Q_PROPERTY(QStringList homeFolders READ homeFolders NOTIFY homeFoldersChanged)
    Q_PROPERTY(QString filter READ filter WRITE setFilter NOTIFY filterChanged)

public:
    enum Role {
        NameRole = Qt::UserRole + 1,
        PathRole,
        DirectoryRole,
        SizeRole,
        ModifiedRole,
        ExtensionRole
    };
    Q_ENUM(Role)

    explicit FileModel(QObject *parent = nullptr);

    [[nodiscard]] int rowCount(const QModelIndex &parent = QModelIndex()) const override;
    [[nodiscard]] QVariant data(const QModelIndex &index, int role) const override;
    [[nodiscard]] QHash<int, QByteArray> roleNames() const override;
    [[nodiscard]] QString currentPath() const;
    [[nodiscard]] bool canGoBack() const { return !m_previous.isEmpty(); }
    [[nodiscard]] bool canGoForward() const { return !m_next.isEmpty(); }
    [[nodiscard]] QStringList homeFolders() const { return m_homeFolders; }
    [[nodiscard]] QString filter() const { return m_filter; }
    void setFilter(const QString &value);
    [[nodiscard]] bool openHomeFolder(const QString &path);

    Q_INVOKABLE void setPath(const QString &path);
    Q_INVOKABLE void back();
    Q_INVOKABLE void forward();
    Q_INVOKABLE void home();
    Q_INVOKABLE void up();
    Q_INVOKABLE void refresh();
    Q_INVOKABLE bool activate(int row);
    Q_INVOKABLE bool openCompatible(int row);

signals:
    void currentPathChanged();
    void homeFoldersChanged();
    void filterChanged();
    void error(const QString &message);

private:
    enum class Direction { New, Back, Forward };
    bool navigate(const QString &path, Direction direction = Direction::New);
    void load();
    void updateVisibleEntries();

    QString m_currentPath;
    QString m_filter;
    QStringList m_previous, m_next, m_homeFolders;
    QFileInfoList m_allEntries;
    QFileInfoList m_entries;
};
