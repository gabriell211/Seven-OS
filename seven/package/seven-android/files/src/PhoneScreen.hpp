#pragma once

#include <QHash>
#include <QImage>
#include <QLocalSocket>
#include <QQuickPaintedItem>
#include <QTimer>

// RFB 3.8 client for the local Android display. No network listener or clipboard sharing.
class PhoneScreen : public QQuickPaintedItem
{
    Q_OBJECT
    Q_PROPERTY(QString socketPath READ socketPath WRITE setSocketPath NOTIFY socketPathChanged)
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(int frameWidth READ frameWidth NOTIFY frameSizeChanged)
    Q_PROPERTY(int frameHeight READ frameHeight NOTIFY frameSizeChanged)

public:
    explicit PhoneScreen(QQuickItem *parent = nullptr);
    ~PhoneScreen() override;
    QString socketPath() const { return m_path; }
    void setSocketPath(const QString &path);
    bool connected() const { return m_connected; }
    QString error() const { return m_error; }
    int frameWidth() const { return m_frame.width(); }
    int frameHeight() const { return m_frame.height(); }
    void paint(QPainter *painter) override;

signals:
    void socketPathChanged();
    void connectedChanged();
    void errorChanged();
    void frameSizeChanged();

protected:
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void mouseUngrabEvent() override;
    void hoverMoveEvent(QHoverEvent *event) override;
    void wheelEvent(QWheelEvent *event) override;
    void keyPressEvent(QKeyEvent *event) override;
    void keyReleaseEvent(QKeyEvent *event) override;
    void focusOutEvent(QFocusEvent *event) override;

private:
    enum class Stage { Version, Security, Result, Init, Message, Rectangle, Pixels };

    void connectDisplay();
    void reset(const QString &message = {}, bool retry = false);
    void consume();
    bool readMessage();
    bool resizeFrame(int width, int height);
    void finishRectangle();
    void requestFrame(bool incremental);
    QRectF displayRect() const;
    void sendPointer(QPointF point, quint8 buttons);
    void sendKey(quint32 symbol, bool down);

    QLocalSocket m_socket;
    QTimer m_retry;
    QTimer m_deadline;
    QString m_path;
    QString m_error;
    bool m_connected = false;
    bool m_resetting = false;
    Stage m_stage = Stage::Version;
    QImage m_frame;
    QRect m_region;
    int m_rectangles = 0;
    int m_row = 0;
    bool m_resized = false;
    QHash<int, quint32> m_keys;
    QPointF m_cursor;
    quint8 m_buttons = 0;
    int m_scroll = 0;
};
