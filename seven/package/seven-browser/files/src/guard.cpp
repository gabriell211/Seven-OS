#include "guard.hpp"
#include <algorithm>
#include <iterator>
#include <gio/gio.h>

namespace {
// Reviewed with the browser package. No remote lists or DNS queries.
constexpr const char *trackingHosts[] = {
    "adnxs.com", "ads-twitter.com", "analytics.google.com", "analytics.tiktok.com",
    "api.mixpanel.com", "bat.bing.com", "clarity.ms", "connect.facebook.net",
    "doubleclick.net", "google-analytics.com", "googlesyndication.com", "googletagmanager.com",
    "hotjar.com", "hotjar.io", "scorecardresearch.com", "segment.io",
    "adform.net", "adroll.com", "ads.linkedin.com", "ads.reddit.com", "ads.yahoo.com",
    "adsystem.amazon.com", "amazon-adsystem.com", "analytics.twitter.com", "app-measurement.com",
    "browser-intake-datadoghq.com", "casalemedia.com", "chartbeat.com", "chartbeat.net",
    "connectad.io", "criteo.com", "criteo.net", "demdex.net", "doubleverify.com",
    "events.reddit.com", "flashtalking.com", "fullstory.com", "googleadservices.com",
    "heapanalytics.com", "mouseflow.com", "omtrdc.net", "openx.net",
    "outbrain.com", "pixel.facebook.com", "quantserve.com",
    "rubiconproject.com", "snap.licdn.com", "smartadserver.com",
    "taboola.com", "tr.snapchat.com"
};

std::string canonicalHost(const std::string &name) {
    if (name.empty() || name.size() > 1024 || name.find('\0') != std::string::npos) return {};
    std::string raw = name;
    if (raw.front() == '[' && raw.back() == ']' && raw.find(':') != std::string::npos)
        raw = raw.substr(1,raw.size()-2);
    if (auto *address = g_inet_address_new_from_string(raw.c_str())) {
        auto *value = g_inet_address_to_string(address);
        std::string canonical(value);
        g_free(value);
        g_object_unref(address);
        return canonical;
    }
    auto *ascii = g_hostname_to_ascii(raw.c_str());
    if (!ascii) return {};
    std::string domain(ascii);
    g_free(ascii);
    if (!domain.empty() && domain.back() == '.') domain.pop_back();
    for (char &c : domain) c = g_ascii_tolower(c);
    return domain;
}
}

size_t GuardRules::trackerCount() { return std::size(trackingHosts); }

std::string GuardRules::normalize(const std::string &name) {
    auto domain = canonicalHost(name);
    if (domain.empty() || domain.size() > 253) return {};
    if (g_hostname_is_ip_address(domain.c_str())) return domain;
    size_t length = 0;
    char prev = 0;
    for (char c : domain) {
        if (c == '.') {
            if (!length || prev == '-') return {};
            length = 0;
        } else {
            if ((!g_ascii_isalnum(c) && (c != '-' || !length)) || ++length > 63) return {};
        }
        prev = c;
    }
    if (!length || prev == '-') return {};
    return domain;
}

GuardBlock GuardRules::check(const std::string &uri) const {
    auto *scheme = g_uri_peek_scheme(uri.c_str());
    if (!scheme) return GuardBlock::None;
    const bool http = g_ascii_strcasecmp(scheme,"http") == 0;
    if (!http && g_ascii_strcasecmp(scheme,"https") != 0) return GuardBlock::None;
    if (http && httpsOnly) return GuardBlock::Insecure;
    // An unusual path or a non-standard label on a CDN must not bypass
    // a block on its parent. Strict label validation is for saved rules.
    auto flags = static_cast<GUriFlags>(G_URI_FLAGS_ENCODED | G_URI_FLAGS_PARSE_RELAXED);
    auto *parsed = g_uri_parse(uri.c_str(),flags,nullptr);
    if (!parsed) return GuardBlock::None;
    const char *host = g_uri_get_host(parsed);
    auto domain = canonicalHost(host ? host : "");
    g_uri_unref(parsed);
    // Match whole labels. Names like "notexample.org" are independent.
    const bool literal = g_hostname_is_ip_address(domain.c_str());
    const bool checkTrackers = trackers && !trackerExceptions.count(domain);
    bool hit = false;
    while (!domain.empty()) {
        if (domains.count(domain)) return GuardBlock::Domain;
        if (checkTrackers && std::find(std::begin(trackingHosts),std::end(trackingHosts),domain)
                != std::end(trackingHosts)) hit = true;
        auto dot = domain.find('.');
        if (literal || dot == std::string::npos) break;
        domain.erase(0,dot + 1);
    }
    return hit ? GuardBlock::Tracker : GuardBlock::None;
}

GVariant *GuardRules::serialize() const {
    GVariantBuilder blocks, exceptions;
    g_variant_builder_init(&blocks,G_VARIANT_TYPE("as"));
    g_variant_builder_init(&exceptions,G_VARIANT_TYPE("as"));
    for (const auto &name : domains) g_variant_builder_add(&blocks,"s",name.c_str());
    for (const auto &name : trackerExceptions) g_variant_builder_add(&exceptions,"s",name.c_str());
    return g_variant_new("(bbbasas)",trackers,httpsOnly,privacySignal,&blocks,&exceptions);
}

void GuardRules::update(GVariant *data) {
    if (!data || !g_variant_is_of_type(data,G_VARIANT_TYPE("(bbbasas)"))) return;
    gboolean track, secure, signal;
    GVariantIter *blocks, *exceptions;
    g_variant_get(data,"(bbbasas)",&track,&secure,&signal,&blocks,&exceptions);
    trackers = track;
    httpsOnly = secure;
    privacySignal = signal;
    auto replace = [](auto &dest, GVariantIter *items) {
        dest.clear();
        const gchar *host;
        for (size_t i=0; i<maxDomains && g_variant_iter_next(items,"&s",&host); ++i) {
            const auto name = normalize(host);
            if (!name.empty()) dest.emplace(name);
        }
        g_variant_iter_free(items);
    };
    replace(domains,blocks);
    replace(trackerExceptions,exceptions);
}
