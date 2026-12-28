#include "navigation.hpp"
#include <gio/gio.h>
#include <algorithm>
#include <iterator>

namespace {
string take(gchar *value) {
    string text = value ? value : "";
    g_free(value);
    return text;
}
string folder() { return string(g_get_user_config_dir()) + "/seven-browser"; }
string file() { return folder() + "/perfil.ini"; }

std::vector<Link> readLinks(GKeyFile *cfg, const char *group, int maximum) {
    std::vector<Link> out;
    const int count = std::clamp(g_key_file_get_integer(cfg, group, "count", nullptr), 0, maximum);
    for (int index = 0; index < count; ++index) {
        string key = std::to_string(index);
        string uri = take(g_key_file_get_string(cfg, group, ("uri" + key).c_str(), nullptr));
        string name = take(g_key_file_get_string(cfg, group, ("name" + key).c_str(), nullptr));
        if (webAddress(uri)) out.push_back({name.empty() ? hostOf(uri) : name, uri});
    }
    return out;
}

void writeLinks(GKeyFile *cfg, const char *group, const std::vector<Link> &items) {
    g_key_file_set_integer(cfg, group, "count", static_cast<int>(items.size()));
    for (size_t index = 0; index < items.size(); ++index) {
        string key = std::to_string(index);
        g_key_file_set_string(cfg, group, ("uri" + key).c_str(), items[index].uri.c_str());
        g_key_file_set_string(cfg, group, ("name" + key).c_str(), items[index].name.c_str());
    }
}
}

string trim(const string &text) {
    auto a = text.find_first_not_of(" \t\n\r");
    return a == string::npos ? "" : text.substr(a, text.find_last_not_of(" \t\n\r") - a + 1);
}

string hostOf(const string &uri) {
    GUri *parsed = g_uri_parse(uri.c_str(), G_URI_FLAGS_ENCODED, nullptr);
    if (!parsed) return {};
    const char *host = g_uri_get_host(parsed);
    string value = host ? host : "";
    g_uri_unref(parsed);
    return value;
}

bool webAddress(const string &uri) {
    if (uri.empty() || uri.size() > 65536 || uri.find_first_of("\r\n\t\\ ") != string::npos) return false;
    GUri *parsed = g_uri_parse(uri.c_str(), G_URI_FLAGS_ENCODED, nullptr);
    if (!parsed) return false;
    const char *scheme = g_uri_get_scheme(parsed);
    const char *host = g_uri_get_host(parsed);
    bool valid = host && *host && !g_uri_get_userinfo(parsed) && scheme &&
        (g_ascii_strcasecmp(scheme, "https") == 0 || g_ascii_strcasecmp(scheme, "http") == 0);
    g_uri_unref(parsed);
    return valid;
}

string resolve(const string &input, int engine, bool allowSearch) {
    const string raw = trim(input);
    if (raw.empty() || raw.size() > 8192 || raw.find_first_of("\t\n\r") != string::npos) return {};
    if (webAddress(raw)) return raw;
    auto end = raw.find_first_of("/?#");
    const string authority = raw.substr(0, end);
    string host = authority.substr(0, authority.find(':'));
    const bool local = host == "localhost" || host == "127.0.0.1" ||
        authority == "[::1]" || authority.rfind("[::1]:", 0) == 0;
    const bool domain = host.find('.') != string::npos && host.front() != '.' && host.back() != '.';
    if (raw.find(' ') == string::npos && authority.find('@') == string::npos &&
        (domain || local || (!authority.empty() && authority.front() == '['))) {
        string guess = (local ? "http://" : "https://") + raw;
        if (webAddress(guess)) return guess;
    }
    if (!allowSearch || raw.find("://") != string::npos || g_uri_peek_scheme(raw.c_str())) return {};
    engine = std::clamp(engine, 0, static_cast<int>(std::size(engines)) - 1);
    return string(engines[engine].endpoint) + take(g_uri_escape_string(raw.c_str(), nullptr, FALSE));
}

Library::Library() {
    GKeyFile *cfg = g_key_file_new();
    g_key_file_load_from_file(cfg, file().c_str(), G_KEY_FILE_NONE, nullptr);
    engine = std::clamp(g_key_file_get_integer(cfg, "ui", "engine", nullptr), 0, 2);
    clock = !g_key_file_get_boolean(cfg, "ui", "hideClock", nullptr);
    showLinks = !g_key_file_get_boolean(cfg, "ui", "hideLinks", nullptr);
    twilight = g_key_file_get_boolean(cfg, "ui", "twilight", nullptr);
    guard.trackers = !g_key_file_get_boolean(cfg,"guard","allowTrackers",nullptr);
    guard.httpsOnly = g_key_file_get_boolean(cfg,"guard","httpsOnly",nullptr);
    guard.privacySignal = !g_key_file_get_boolean(cfg,"guard","disablePrivacySignal",nullptr);
    auto **exceptions = g_key_file_get_string_list(cfg,"guard","trackerExceptions",nullptr,nullptr);
    for (size_t i=0; exceptions && exceptions[i] && i<GuardRules::maxDomains; ++i) {
        auto name = GuardRules::normalize(exceptions[i]);
        if (!name.empty()) guard.trackerExceptions.insert(name);
    }
    g_strfreev(exceptions);
    auto **blocked = g_key_file_get_string_list(cfg,"guard","domains",nullptr,nullptr);
    for (size_t i = 0; blocked && blocked[i] && i < GuardRules::maxDomains; ++i) {
        auto name = GuardRules::normalize(blocked[i]);
        if (!name.empty()) guard.domains.insert(name);
    }
    g_strfreev(blocked);
    favorites = readLinks(cfg, "favorites", 10000);
    history = readLinks(cfg, "history", 300);
    if (g_key_file_has_key(cfg, "shortcuts", "count", nullptr)) {
        shortcuts = readLinks(cfg, "shortcuts", 8);
    } else {
        shortcuts = {{"YouTube","https://www.youtube.com/"},{"Gmail","https://mail.google.com/"},
            {"GitHub","https://github.com/"},{"Wikipédia","https://pt.wikipedia.org/"},
            {"Maps","https://maps.google.com/"}};
    }
    g_key_file_unref(cfg);
}

bool Library::save() const {
    if (g_mkdir_with_parents(folder().c_str(), 0700) < 0) return false;
    GKeyFile *cfg = g_key_file_new();
    g_key_file_set_integer(cfg, "ui", "engine", engine);
    g_key_file_set_boolean(cfg, "ui", "hideClock", !clock);
    g_key_file_set_boolean(cfg, "ui", "hideLinks", !showLinks);
    g_key_file_set_boolean(cfg, "ui", "twilight", twilight);
    g_key_file_set_boolean(cfg,"guard","allowTrackers",!guard.trackers);
    g_key_file_set_boolean(cfg,"guard","httpsOnly",guard.httpsOnly);
    g_key_file_set_boolean(cfg,"guard","disablePrivacySignal",!guard.privacySignal);
    std::vector<const char*> exceptions;
    for (const auto &name : guard.trackerExceptions) exceptions.push_back(name.c_str());
    if (!exceptions.empty()) g_key_file_set_string_list(cfg,"guard","trackerExceptions",exceptions.data(),exceptions.size());
    std::vector<const char*> domains;
    for (const auto &domain : guard.domains) domains.push_back(domain.c_str());
    if (!domains.empty()) g_key_file_set_string_list(cfg,"guard","domains",domains.data(),domains.size());
    writeLinks(cfg, "shortcuts", shortcuts);
    writeLinks(cfg, "favorites", favorites);
    writeLinks(cfg, "history", history);
    gsize size = 0;
    gchar *data = g_key_file_to_data(cfg, &size, nullptr);
    bool ok = g_file_set_contents_full(file().c_str(), data, size, G_FILE_SET_CONTENTS_CONSISTENT, 0600, nullptr);
    g_free(data);
    g_key_file_unref(cfg);
    return ok;
}

bool Library::favorite(const string &uri) const {
    return std::any_of(favorites.begin(), favorites.end(), [&](const Link &l) { return l.uri == uri; });
}

void Library::remember(const Link &link) {
    if (!webAddress(link.uri)) return;
    history.erase(std::remove_if(history.begin(), history.end(), [&](const Link &l) {
        return l.uri == link.uri;
    }), history.end());
    history.insert(history.begin(), link);
    if (history.size() > 300) history.resize(300);
    save();
}
