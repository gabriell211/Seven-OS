#pragma once
#include <glib.h>
#include <set>
#include <string>

enum class GuardBlock { None, Domain, Tracker, Insecure };

// The web process receives these rules, never the profile, cookies or history.
struct GuardRules {
    static constexpr size_t maxDomains = 128;
    bool trackers = true;
    bool httpsOnly = false;
    bool privacySignal = true;
    // Exceptions apply to a single exact host and only the built-in list.
    std::set<std::string> trackerExceptions;
    std::set<std::string> domains;

    static std::string normalize(const std::string &name);
    static size_t trackerCount();
    GuardBlock check(const std::string &uri) const;
    GVariant *serialize() const;
    void update(GVariant *value);
};
