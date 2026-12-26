#include "PhoneScreen.hpp"

#include <QDataStream>
#include <QDir>
#include <QFile>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QPainter>
#include <QtEndian>
#include <algorithm>
#include <cerrno>
#include <sys/stat.h>
#include <unistd.h>
#include <utility>

namespace {
constexpr int desktopSize = -223;
constexpr int maxDimension = 8192;
constexpr int maxPixels = 16 * 1024 * 1024;

quint16 read16(const QByteArray &data, int offset)
{
    return qFromBigEndian<quint16>(data.constData() + offset);
}

quint32 read32(const QByteArray &data, int offset)
{
    return qFromBigEndian<quint32>(data.constData() + offset);
}

quint8 buttonMask(Qt::MouseButtons buttons)
{
    return (buttons.testFlag(Qt::LeftButton) ? 1 : 0)
        | (buttons.testFlag(Qt::MiddleButton) ? 2 : 0)
        | (buttons.testFlag(Qt::RightButton) ? 4 : 0);
}

quint32 keySymbol(const QKeyEvent &event)
{
    // Wayland supplies XKB keysyms. Map Qt events as well for software keyboards.
    if (event.nativeVirtualKey()) return event.nativeVirtualKey();
    const int key = event.key();
    if (key >= Qt::Key_F1 && key <= Qt::Key_F12) return 0xffbe + key - Qt::Key_F1;
    switch (key) {
    case Qt::Key_Backspace: return 0xff08;
    case Qt::Key_Tab: case Qt::Key_Backtab: return 0xff09;
    case Qt::Key_Return: case Qt::Key_Enter: return 0xff0d;
    case Qt::Key_Back: case Qt::Key_Escape: return 0xff1b;
    case Qt::Key_Home: return 0xff50;
    case Qt::Key_Left: return 0xff51;
    case Qt::Key_Up: return 0xff52;
    case Qt::Key_Right: return 0xff53;
    case Qt::Key_Down: return 0xff54;
    case Qt::Key_PageUp: return 0xff55;
    case Qt::Key_PageDown: return 0xff56;
    case Qt::Key_End: return 0xff57;
    case Qt::Key_Insert: return 0xff63;
    case Qt::Key_Delete: return 0xffff;
    case Qt::Key_Shift: return 0xffe1;
    case Qt::Key_Control: return 0xffe3;
    case Qt::Key_Alt: return 0xffe9;
    case Qt::Key_Meta: return 0xffeb;
    default: break;
    }
    const auto text = event.text().toUcs4();
    if (!text.isEmpty() && text.first() >= 32)
        return text.first() <= 255 ? text.first() : 0x01000000u | text.first();
    if (key >= Qt::Key_A && key <= Qt::Key_Z) return 'a' + key - Qt::Key_A;
    return key >= 32 && key <= 126 ? key : 0;
}
}

PhoneScreen::PhoneScreen(QQuickItem *parent)
    : QQuickPaintedItem(parent), m_socket(this)
{
    setAcceptedMouseButtons(Qt::LeftButton | Qt::MiddleButton | Qt::RightButton);
    setAcceptHoverEvents(true);
    setActiveFocusOnTab(true);
    m_retry.setSingleShot(true);
    m_deadline.setSingleShot(true);
    m_socket.setReadBufferSize(2 * 1024 * 1024);
    connect(&m_retry, &QTimer::timeout, this, &PhoneScreen::connectDisplay);
    connect(&m_deadline, &QTimer::timeout, this, [this] {
        reset(tr("A tela do Android não respondeu."), true);
    });
    connect(&m_socket, &QLocalSocket::readyRead, this, &PhoneScreen::consume);
    connect(&m_socket, &QLocalSocket::errorOccurred, this, [this](QLocalSocket::LocalSocketError code) {
        const bool starting = !m_connected && (code == QLocalSocket::ServerNotFoundError
                                              || code == QLocalSocket::ConnectionRefusedError);
        reset(starting ? QString() : tr("Falha na conexão com a tela do Android."), true);
    });
    connect(&m_socket, &QLocalSocket::disconnected, this, [this] {
        reset(tr("A tela do Android foi desconectada."), true);
    });
}

PhoneScreen::~PhoneScreen()
{
    // Closing the socket can emit disconnected after the framebuffer has been destroyed.
    m_socket.disconnect(this);
    m_socket.abort();
}

void PhoneScreen::setSocketPath(const QString &path)
{
    if (m_path == path) return;
    reset();
    m_path = path;
    emit socketPathChanged();
    if (!m_path.isEmpty()) connectDisplay();
}

void PhoneScreen::connectDisplay()
{
    if (!QDir::isAbsolutePath(m_path) || m_path.contains(QChar::Null)) {
        reset(tr("Caminho inválido para a tela do Android."));
        return;
    }
    struct stat info {};
    if (::lstat(QFile::encodeName(m_path).constData(), &info) != 0) {
        if (errno == ENOENT) m_retry.start(400);
        else reset(tr("Não foi possível acessar a tela do Android."));
        return;
    }
    if (!S_ISSOCK(info.st_mode) || info.st_uid != ::geteuid()) {
        reset(tr("A conexão da tela não pertence ao usuário atual."));
        return;
    }
    m_deadline.start(10000);
    m_socket.connectToServer(m_path);
}

void PhoneScreen::reset(const QString &message, bool retry)
{
    if (m_resetting) return;
    m_resetting = true;
    m_retry.stop();
    m_deadline.stop();
    m_socket.abort();
    m_stage = Stage::Version;
    m_rectangles = 0;
    m_resized = false;
    m_keys.clear();
    m_buttons = 0;
    m_scroll = 0;
    if (!m_frame.isNull()) {
        m_frame = {};
        emit frameSizeChanged();
        update();
    }
    if (m_connected) {
        m_connected = false;
        emit connectedChanged();
    }
    if (m_error != message) {
        m_error = message;
        emit errorChanged();
    }
    m_resetting = false;
    if (retry && !m_path.isEmpty()) m_retry.start(600);
}

bool PhoneScreen::resizeFrame(int width, int height)
{
    if (width < 1 || height < 1 || width > maxDimension || height > maxDimension
        || width * height > maxPixels) return false;
    QImage frame(width, height, QImage::Format_RGB32);
    if (frame.isNull()) return false;
    frame.fill(Qt::black);
    m_frame = std::move(frame);
    emit frameSizeChanged();
    return true;
}

void PhoneScreen::consume()
{
    // Fixed-size headers are only consumed once complete. Raw pixels stream one row at a time.
    while (m_socket.bytesAvailable() && readMessage()) {}
}

bool PhoneScreen::readMessage()
{
    const auto available = m_socket.bytesAvailable();
    switch (m_stage) {
    case Stage::Version:
        if (available < 12) return false;
        if (m_socket.read(12) != "RFB 003.008\n") break;
        m_socket.write("RFB 003.008\n", 12);
        m_stage = Stage::Security;
        return true;
    case Stage::Security: {
        const int count = quint8(m_socket.peek(1).at(0));
        if (!count) break;
        if (available < 1 + count) return false;
        if (!m_socket.read(1 + count).mid(1).contains(char(1))) break;
        m_socket.putChar(1); // Security type None, on a per-user Unix socket.
        m_stage = Stage::Result;
        return true;
    }
    case Stage::Result:
        if (available < 4) return false;
        if (read32(m_socket.read(4), 0) != 0) break;
        m_socket.putChar(1); // Shared session.
        m_stage = Stage::Init;
        return true;
    case Stage::Init: {
        if (available < 24) return false;
        const auto header = m_socket.peek(24);
        const quint32 nameLength = read32(header, 20);
        if (nameLength > 65536) break;
        if (available < 24 + nameLength) return false;
        m_socket.skip(24 + nameLength);
        if (!resizeFrame(read16(header, 0), read16(header, 2))) break;
        // SetPixelFormat: little-endian B,G,R,padding. SetEncodings: Raw and DesktopSize.
        m_socket.write(QByteArray::fromHex("00000000 20180001 00ff00ff 00ff1008 00000000"));
        QDataStream out(&m_socket);
        out << quint8(2) << quint8(0) << quint16(2) << qint32(0) << qint32(desktopSize);
        m_stage = Stage::Message;
        m_deadline.stop();
        requestFrame(false);
        m_connected = true;
        if (!m_error.isEmpty()) {
            m_error.clear();
            emit errorChanged();
        }
        emit connectedChanged();
        return true;
    }
    case Stage::Message: {
        const int type = quint8(m_socket.peek(1).at(0));
        if (type == 2) { // Bell
            m_socket.skip(1);
            return true;
        }
        if (type == 3) { // Ignore clipboard messages.
            if (available < 8) return false;
            const quint32 bytes = read32(m_socket.peek(8), 4);
            if (bytes > 1024 * 1024) break;
            if (available < 8 + bytes) return false;
            m_socket.skip(8 + bytes);
            return true;
        }
        if (type != 0) break;
        if (available < 4) return false;
        m_rectangles = read16(m_socket.read(4), 2);
        if (m_rectangles) m_stage = Stage::Rectangle;
        else requestFrame(true);
        return true;
    }
    case Stage::Rectangle: {
        if (available < 12) return false;
        const auto header = m_socket.read(12);
        const int x = read16(header, 0), y = read16(header, 2);
        const int width = read16(header, 4), height = read16(header, 6);
        const auto encoding = qFromBigEndian<qint32>(header.constData() + 8);
        if (encoding == desktopSize) {
            if (!resizeFrame(width, height)) break;
            m_resized = true;
            finishRectangle();
            return true;
        }
        if (encoding != 0 || !width || !height || x + width > frameWidth() || y + height > frameHeight()) break;
        m_region = QRect(x, y, width, height);
        m_row = y;
        m_stage = Stage::Pixels;
        return true;
    }
    case Stage::Pixels: {
        const int bytes = m_region.width() * 4;
        if (available < bytes) return false;
        auto *pixels = reinterpret_cast<QRgb *>(m_frame.scanLine(m_row)) + m_region.x();
        if (m_socket.read(reinterpret_cast<char *>(pixels), bytes) != bytes) break;
        for (int x = 0; x < m_region.width(); ++x)
            pixels[x] = qFromLittleEndian(pixels[x]) | 0xff000000u;
        if (++m_row > m_region.bottom()) finishRectangle();
        return true;
    }
    }
    reset(tr("Resposta inválida da tela do Android."));
    return false;
}

void PhoneScreen::finishRectangle()
{
    if (--m_rectangles > 0) {
        m_stage = Stage::Rectangle;
        return;
    }
    m_stage = Stage::Message;
    update();
    requestFrame(!m_resized);
    m_resized = false;
}

void PhoneScreen::requestFrame(bool incremental)
{
    QDataStream out(&m_socket);
    out << quint8(3) << quint8(incremental) << quint16(0) << quint16(0)
        << quint16(frameWidth()) << quint16(frameHeight());
}

QRectF PhoneScreen::displayRect() const
{
    const QSizeF scaled = QSizeF(m_frame.size()).scaled(size(), Qt::KeepAspectRatio);
    return QRectF((width() - scaled.width()) / 2, (height() - scaled.height()) / 2,
                  scaled.width(), scaled.height());
}

void PhoneScreen::paint(QPainter *painter)
{
    painter->fillRect(boundingRect(), Qt::black);
    if (!m_frame.isNull()) {
        painter->setRenderHint(QPainter::SmoothPixmapTransform);
        painter->drawImage(displayRect(), m_frame);
    }
}

void PhoneScreen::sendPointer(QPointF point, quint8 buttons)
{
    if (!m_connected || width() <= 0 || height() <= 0) return;
    const QRectF area = displayRect();
    const int x = std::clamp(int((point.x() - area.x()) * frameWidth() / area.width()), 0, frameWidth() - 1);
    const int y = std::clamp(int((point.y() - area.y()) * frameHeight() / area.height()), 0, frameHeight() - 1);
    m_cursor = point;
    m_buttons = buttons;
    QDataStream out(&m_socket);
    out << quint8(5) << buttons << quint16(x) << quint16(y);
}

void PhoneScreen::mousePressEvent(QMouseEvent *event)
{
    if (!m_connected || !displayRect().contains(event->position())) {
        event->ignore();
        return;
    }
    forceActiveFocus(Qt::MouseFocusReason);
    sendPointer(event->position(), buttonMask(event->buttons()));
    event->accept();
}

void PhoneScreen::mouseMoveEvent(QMouseEvent *event)
{
    sendPointer(event->position(), buttonMask(event->buttons()));
}

void PhoneScreen::mouseReleaseEvent(QMouseEvent *event)
{
    sendPointer(event->position(), buttonMask(event->buttons()));
}

void PhoneScreen::mouseUngrabEvent()
{
    if (m_buttons) sendPointer(m_cursor, 0);
}

void PhoneScreen::hoverMoveEvent(QHoverEvent *event)
{
    if (m_connected && displayRect().contains(event->position()))
        sendPointer(event->position(), 0);
}

void PhoneScreen::wheelEvent(QWheelEvent *event)
{
    if (!m_connected || !displayRect().contains(event->position())) {
        event->ignore();
        return;
    }
    m_scroll += std::clamp(event->angleDelta().y(), -1440, 1440);
    const auto mask = buttonMask(event->buttons());
    while (std::abs(m_scroll) >= 120) {
        sendPointer(event->position(), mask | (m_scroll > 0 ? 8 : 16));
        sendPointer(event->position(), mask);
        m_scroll += m_scroll > 0 ? -120 : 120;
    }
    event->accept();
}

void PhoneScreen::sendKey(quint32 symbol, bool down)
{
    QDataStream out(&m_socket);
    out << quint8(4) << quint8(down) << quint16(0) << symbol;
}

void PhoneScreen::keyPressEvent(QKeyEvent *event)
{
    const quint32 symbol = keySymbol(*event);
    if (!m_connected || !symbol) {
        event->ignore();
        return;
    }
    m_keys.insert(event->key(), symbol);
    sendKey(symbol, true);
    event->accept();
}

void PhoneScreen::keyReleaseEvent(QKeyEvent *event)
{
    if (!m_connected || !m_keys.contains(event->key())) {
        event->ignore();
        return;
    }
    if (!event->isAutoRepeat()) sendKey(m_keys.take(event->key()), false);
    event->accept();
}

void PhoneScreen::focusOutEvent(QFocusEvent *event)
{
    if (m_connected) {
        for (quint32 symbol : std::as_const(m_keys)) sendKey(symbol, false);
        m_keys.clear();
        mouseUngrabEvent();
    }
    QQuickPaintedItem::focusOutEvent(event);
}
