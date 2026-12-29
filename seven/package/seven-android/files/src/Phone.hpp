#pragma once

#include "Device.hpp"

class Phone final
{
public:
    using Notify = std::function<void(const QString &)>;
    using ScanProgress = std::function<void(int)>;
    Phone(const QString &directory, Notify notify, ScanProgress progress = [](int) {});
    QString openInstalled(const QString &id);
    QString openApk(const QString &path);

private:
    QString submit(const Device::App &request, const QString &digest);
    void refreshApps() const;
    QString m_directory;
    Notify m_notify;
    ScanProgress m_progress;
};
