// SPDX-License-Identifier: MIT
#pragma once
#include <functional>
#include <optional>
#include <string>
#include <sys/stat.h>

// Keep the previously chosen file intact until the new content is accepted.
class Download {
public:
    enum class Result { Clear, Blocked, Unverified, Unavailable, Removed };
    Download() = default;
    Download(const Download &) = delete;
    Download &operator=(const Download &) = delete;
    ~Download();
    bool prepare(const std::string &destination);
    const std::string &path() const { return staged; }
    bool publish();
    void scan(std::function<void(Result)> done);
private:
    std::string folder, staged, target;
    std::optional<struct stat> original, sample;
};
