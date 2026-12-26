#include "FileModel.hpp"

#include "SystemBridge.hpp"

#include <QDir>
#include <QFile>
#include <QFileInfo>

static QUrl readInternetShortcut(const QFileInfo &entry)
{
    QFile file(entry.absoluteFilePath());
    constexpr qint64 maximumSize = 16384;
    if (!entry.isFile() || !file.open(QIODevice::ReadOnly)) {
        return {};
    }
    const QByteArray bytes = file.read(maximumSize + 1);
    if (bytes.size() > maximumSize) {
        return {};
    }

    bool inShortcut = false;
    const auto lines = QString::fromUtf8(bytes).split('\n');
    for (const auto &raw : lines) {
        const auto line = raw.trimmed();
        if (line.startsWith('[')) {
            inShortcut = line.compare(QStringLiteral("[InternetShortcut]"), Qt::CaseInsensitive) == 0;
        } else if (inShortcut && line.startsWith(QStringLiteral("URL="), Qt::CaseInsensitive)) {
            return QUrl(line.mid(4).trimmed(), QUrl::StrictMode);
        }
    }
    return {};
}

FileModel::FileModel(QObject *parent)
    : QAbstractListModel(parent),
      m_currentPath(QDir::homePath())
{
    if (m_currentPath.isEmpty() || !QDir(m_currentPath).exists()) {
        m_currentPath = QStringLiteral("/");
    }
    load();
}

int FileModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : m_entries.size();
}

QVariant FileModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= m_entries.size()) {
        return {};
    }

    const QFileInfo &entry = m_entries.at(index.row());

    switch (role) {
    case NameRole:
        return entry.fileName();
    case PathRole:
        return entry.absoluteFilePath();
    case DirectoryRole:
        return entry.isDir();
    case SizeRole:
        return entry.isDir() ? QVariant{} : QVariant::fromValue(entry.size());
    case ModifiedRole:
        return entry.lastModified();
    case ExtensionRole:
        return entry.suffix().toLower();
    default:
        return {};
    }
}

QHash<int, QByteArray> FileModel::roleNames() const
{
    return {
        {NameRole, "name"},
        {PathRole, "path"},
        {DirectoryRole, "isDirectory"},
        {SizeRole, "size"},
        {ModifiedRole, "modified"},
        {ExtensionRole, "extension"}
    };
}

QString FileModel::currentPath() const
{
    return m_currentPath;
}

void FileModel::setPath(const QString &path)
{
    const QDir directory(path);
    if (!directory.exists()) {
        emit error(QStringLiteral("Pasta não encontrada: %1").arg(path));
        return;
    }

    m_currentPath = directory.absolutePath();
    load();
    emit currentPathChanged();
}

void FileModel::home()
{
    setPath(QDir::homePath());
}

void FileModel::up()
{
    QDir directory(m_currentPath);
    if (directory.cdUp()) {
        setPath(directory.absolutePath());
    }
}

void FileModel::refresh()
{
    load();
}

bool FileModel::activate(int row)
{
    if (row < 0 || row >= m_entries.size()) {
        return false;
    }

    const QFileInfo entry = m_entries.at(row);
    if (entry.isDir()) {
        setPath(entry.absoluteFilePath());
        return true;
    }

    QString program;
    const QString extension = entry.suffix().toLower();

    // A web shortcut is data even when it carries an executable permission bit.
    if (extension == QStringLiteral("url")) {
        if (!SystemBridge::openWebLink(readInternetShortcut(entry))) {
            emit error(tr("Falha ao abrir o atalho. Verifique o endereço HTTP ou HTTPS."));
            return false;
        }
        return true;
    }

    if (extension == QStringLiteral("exe")) {
        program = QStringLiteral("/usr/bin/seven-winexec");
    } else if (extension == QStringLiteral("msi")) {
        program = QStringLiteral("/usr/bin/seven-wininstall");
    } else if (entry.isExecutable()) {
        program = entry.absoluteFilePath();
    } else {
        emit error(QStringLiteral("Ainda não há aplicativo associado a %1").arg(entry.fileName()));
        return false;
    }

    QStringList arguments;
    if (extension == QStringLiteral("exe") || extension == QStringLiteral("msi")) {
        if (!QFileInfo(QStringLiteral("/usr/bin/wine")).isExecutable()) {
            emit error(tr("Wine não está instalado nesta imagem."));
            return false;
        }
        arguments << entry.absoluteFilePath();
    }
    const bool started = SystemBridge::startClient(program, arguments);

    if (!started) {
        emit error(QStringLiteral("Não foi possível abrir %1").arg(entry.fileName()));
    }

    return started;
}

void FileModel::load()
{
    beginResetModel();

    QDir directory(m_currentPath);
    directory.setFilter(QDir::AllEntries | QDir::NoDotAndDotDot | QDir::Readable);
    directory.setSorting(QDir::DirsFirst | QDir::Name | QDir::IgnoreCase);
    m_entries = directory.entryInfoList();

    endResetModel();
}
