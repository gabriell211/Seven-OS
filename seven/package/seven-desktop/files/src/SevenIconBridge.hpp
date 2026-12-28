#pragma once
#include <QHash>
#include <QObject>
#include <QString>

class QWaylandCompositor;
class QWaylandXdgToplevel;

// Icon pixels belong to the client. Copy them before releasing its shared
// memory and never pass a client-supplied file name or URI to Qt Quick.
class SevenIconBridge final : public QObject {
    Q_OBJECT
    Q_PROPERTY(int revision READ revision NOTIFY changed)
public:
    void attach(QWaylandCompositor *compositor);
    void stage(QWaylandXdgToplevel *window, const QString &data);
    int revision() const { return generation; }
    Q_INVOKABLE QString iconFor(QObject *window, int) const { return active.value(window); }
signals:
    void changed();
private:
    int generation = 0;
    QHash<QObject *, QString> active, pending;
};
