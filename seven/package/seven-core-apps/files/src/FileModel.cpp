#include "FileModel.hpp"

#include "SystemBridge.hpp"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <utility>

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

bool FileModel::openHomeFolder(const QString &path)
{
    // Desktop shortcuts may only select an existing folder in the user's home.
    // Resolve links first and navigate to the resolved directory, never a file.
    if (!QDir::isAbsolutePath(path)) {
        return false;
    }
    const QString home = QDir::home().canonicalPath();
    const QString folder = QFileInfo(path).canonicalFilePath();
    if (home.isEmpty() || home == QStringLiteral("/")
        || (folder != home && !folder.startsWith(home + QLatin1Char('/')))) {
        return false;
    }
    return navigate(folder);
}

void FileModel::setPath(const QString &path)
{
    navigate(path);
}

void FileModel::back()
{
    if (canGoBack()) {
        navigate(m_previous.last(), Direction::Back);
    }
}

void FileModel::forward()
{
    if (canGoForward()) {
        navigate(m_next.last(), Direction::Forward);
    }
}

bool FileModel::navigate(const QString &path, Direction direction)
{
    if (path.isEmpty()) {
        emit error(tr("Digite o caminho de uma pasta."));
        return false;
    }
    const QDir directory(QDir(m_currentPath).absoluteFilePath(path));
    if (!directory.exists()) {
        emit error(QStringLiteral("Pasta não encontrada: %1").arg(path));
        return false;
    }
    if (!directory.isReadable() || !QFileInfo(directory.path()).isExecutable()) {
        emit error(tr("Sem permissão para acessar %1").arg(path));
        return false;
    }

    const QString destination = directory.absolutePath();
    if (direction == Direction::Back) {
        m_previous.removeLast();
        m_next.append(m_currentPath);
    } else if (direction == Direction::Forward) {
        m_next.removeLast();
        m_previous.append(m_currentPath);
    } else if (destination != m_currentPath) {
        m_previous.append(m_currentPath);
        if (m_previous.size() > 100) m_previous.removeFirst();
        m_next.clear();
    }
    m_currentPath = destination;
    if (!m_filter.isEmpty()) {
        m_filter.clear();
        emit filterChanged();
    }
    load();
    emit currentPathChanged();
    return true;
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

bool FileModel::openCompatible(int row)
{
    if (row < 0 || row >= m_entries.size()) {
        return false;
    }
    const QFileInfo entry(m_entries.at(row).absoluteFilePath());
    const QString extension = entry.suffix().toLower();
    const QString resolved = entry.canonicalFilePath();
    const QFileInfo target(resolved);
    if ((extension != "exe" && extension != "msi") || resolved.isEmpty()
        || target.suffix().toLower() != extension || !target.isFile() || !target.isReadable()) {
        emit error(tr("Escolha um arquivo .exe ou .msi local e legível."));
        return false;
    }
    if (!QFileInfo(QStringLiteral("/usr/bin/wine")).isExecutable()
        || !QFileInfo(QStringLiteral("/usr/libexec/seven-win-x11")).isExecutable()) {
        emit error(tr("O modo de compatibilidade do Wine com X11 não está disponível nesta imagem."));
        return false;
    }
    if (!SystemBridge::startClient(QStringLiteral("/usr/bin/seven-winexec"),
                                   {QStringLiteral("--x11"), QStringLiteral("--software"), resolved})) {
        emit error(tr("Não foi possível abrir o programa em modo de compatibilidade."));
        return false;
    }
    return true;
}

bool FileModel::activate(int row)
{
    if (row < 0 || row >= m_entries.size()) {
        return false;
    }

    // Refresh filesystem metadata in case a link changed after the directory was listed.
    const QFileInfo entry(m_entries.at(row).absoluteFilePath());
    if (entry.isDir()) {
        return navigate(entry.absoluteFilePath());
    }

    QString program;
    const QString extension = entry.suffix().toLower();

    // An APK is data, including when a link hides its suffix or it has the execute bit.
    const QString resolved = entry.canonicalFilePath();
    const QFileInfo target(resolved);
    const QString targetExtension = target.suffix().toLower();
    if (extension.trimmed() == "apk" || targetExtension.trimmed() == "apk") {
        if (extension != "apk" || targetExtension != "apk" || resolved.isEmpty()
            || !target.isFile() || !target.isReadable()) {
            emit error(tr("Escolha um arquivo APK local e legível."));
            return false;
        }
        if (!SystemBridge::startClient(QStringLiteral("/usr/bin/seven-android"), {resolved})) {
            emit error(tr("Não foi possível iniciar o instalador Android."));
            return false;
        }
        return true;
    }

    // Mail remains data even with an executable bit or a misleading symlink.
    if (extension.trimmed() == "eml" || targetExtension.trimmed() == "eml") {
        if (extension != "eml" || targetExtension != "eml" || resolved.isEmpty()
            || !target.isFile() || !target.isReadable()) {
            emit error(tr("Escolha uma mensagem .eml local e legível."));
            return false;
        }
        if (!SystemBridge::startClient(QStringLiteral("/usr/bin/seven-mail"), {resolved})) {
            emit error(tr("Não foi possível abrir a mensagem no Seven Mail."));
            return false;
        }
        return true;
    }

    // A .txt document must never fall through to the executable handler.
    if (extension.trimmed() == "txt" || targetExtension.trimmed() == "txt") {
        const QString home = QDir::home().canonicalPath();
        if (extension != "txt" || targetExtension != "txt" || home.isEmpty()
            || !resolved.startsWith(home + QLatin1Char('/')) || resolved != entry.absoluteFilePath()
            || !target.isFile() || !target.isReadable() || target.isExecutable()) {
            emit error(tr("Escolha um documento .txt da sua pasta pessoal, sem links ou permissão de execução."));
            return false;
        }
        if (!SystemBridge::startClient(QStringLiteral("/usr/libexec/seven-text"), {resolved})) {
            emit error(tr("Não foi possível abrir o editor de texto."));
            return false;
        }
        return true;
    }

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
    QDir directory(m_currentPath);
    directory.setFilter(QDir::AllEntries | QDir::NoDotAndDotDot | QDir::Readable);
    directory.setSorting(QDir::DirsFirst | QDir::Name | QDir::IgnoreCase);
    m_allEntries = directory.entryInfoList();
    if (m_currentPath == QDir::homePath()) {
        QStringList folders;
        for (const auto &entry : std::as_const(m_allEntries)) {
            if (!entry.isDir() || folders.size() == 10) break;
            folders.append(entry.fileName());
        }
        if (m_homeFolders != folders) {
            m_homeFolders = folders;
            emit homeFoldersChanged();
        }
    }
    updateVisibleEntries();
}

void FileModel::setFilter(const QString &value)
{
    if (value == m_filter) return;
    m_filter = value;
    updateVisibleEntries();
    emit filterChanged();
}

void FileModel::updateVisibleEntries()
{
    beginResetModel();
    if (m_filter.isEmpty()) {
        m_entries = m_allEntries;
    } else {
        m_entries.clear();
        for (const auto &entry : std::as_const(m_allEntries)) {
            if (entry.fileName().contains(m_filter, Qt::CaseInsensitive)) {
                m_entries.append(entry);
            }
        }
    }
    endResetModel();
}
