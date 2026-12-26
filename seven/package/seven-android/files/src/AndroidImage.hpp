#pragma once

#include <QString>
#include <functional>

namespace AndroidImage {
bool ready(const QString &dir);
bool prepare(const QString &dir, const QString &source, std::function<void(int)> progress,
             QString &error);
}
