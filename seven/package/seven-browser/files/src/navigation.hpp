#pragma once
#include "guard.hpp"
#include <string>
#include <vector>

using std::string;
struct Link { string name, uri; };
struct Provider { const char *name, *endpoint, *icon; };
inline constexpr Provider engines[] = {
    {"Google", "https://www.google.com/search?q=", "google"},
    {"DuckDuckGo", "https://duckduckgo.com/?q=", "duck"},
    {"Bing", "https://www.bing.com/search?q=", "bing"}
};
string trim(const string &text);
bool webAddress(const string &uri);
string resolve(const string &input, int engine, bool allowSearch = true);
string hostOf(const string &uri);

struct Library {
    GuardRules guard;
    std::vector<Link> favorites, history, shortcuts;
    int engine = 0;
    bool clock = true, showLinks = true, twilight = false;
    Library();
    bool save() const;
    bool favorite(const string &uri) const;
    void remember(const Link &link);
};
