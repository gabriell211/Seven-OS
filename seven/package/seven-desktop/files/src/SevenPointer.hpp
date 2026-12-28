// SPDX-License-Identifier: MIT
#pragma once
#include <memory>
class QObject;
class QWaylandCompositor;
class QQuickWindow;

std::unique_ptr<QObject> createSevenPointer(QWaylandCompositor *compositor, QQuickWindow *window);
