#include "navigation.hpp"
#include <gio/gio.h>
#include <glib/gstdio.h>
#include <iostream>

static int failures = 0;
static void check(bool ok, const char *test) {
    if (!ok) { std::cerr << "Failure: " << test << "\n"; ++failures; }
}

int main() {
    gchar *temp = g_dir_make_tmp("seven-browser-tests-XXXXXX",nullptr);
    if (!temp) return 2;
    g_setenv("XDG_CONFIG_HOME",temp,TRUE);
    check(resolve("  example.com/docs?q=1 ",0)=="https://example.com/docs?q=1","secure by default");
    check(resolve("localhost:5173/app",0)=="http://localhost:5173/app","localhost");
    check(resolve("[::1]:8080",0)=="http://[::1]:8080","IPv6");
    check(resolve("  http://127.0.0.1:8020/ ",1)=="http://127.0.0.1:8020/","loopback");
    check(resolve("C++ & café",1)=="https://duckduckgo.com/?q=C%2B%2B%20%26%20caf%C3%A9","encoded search");
    check(resolve("texto",2)=="https://www.bing.com/search?q=texto","Bing");
    check(resolve("?",0)=="https://www.google.com/search?q=%3F","query punctuation");
    check(resolve("texto",0,false).empty(),"no search for a shortcut");
    check(hostOf("https://example.org:443/a#b")=="example.org","hostname");
    for (const char *bad : {"","  ","https://","javascript:alert(1)","file:///tmp/example","data:text/html,x",
             "https://u:p@example.org","https://good.invalid\\@evil.io/","https://bad.invalid:77777/","https://a\nb"}) {
        check(!webAddress(bad),bad);
        check(resolve(bad,0).empty(),bad);
    }
    check(resolve(string(8193,'x'),0).empty(),"oversize input");
    GuardRules guard;
    check(guard.trackers && !guard.httpsOnly && guard.domains.empty(),"guard defaults");
    check(guard.check("https://metrics.google-analytics.com/pixel") == GuardBlock::Tracker,"tracker subdomain");
    check(guard.check("https://cdn_1.doubleclick.net/pixel") == GuardBlock::Tracker,"CDN subdomain");
    check(guard.check("https://doubleclick.net/50%") == GuardBlock::Tracker,"relaxed path");
    check(guard.check("https://notgoogle-analytics.com/") == GuardBlock::None,"tracker suffix boundary");
    check(guard.check("https://google-analytics.com.example.org/") == GuardBlock::None,"tracker prefix boundary");
    check(guard.check("https://example.org/doubleclick.net") == GuardBlock::None,"ignore path");
    check(guard.check("https://DOUBLECLICK.NET.:8443/path") == GuardBlock::Tracker,"case and port");
    check(guard.check("https://example.org@doubleclick.net/") == GuardBlock::Tracker,"URI authority");
    check(guard.check("http://localhost:3000") == GuardBlock::None,"development HTTP by default");
    check(GuardRules::normalize("BÜCHER.example.") == "xn--bcher-kva.example","internationalized host");
    check(GuardRules::normalize("[::1]") == "::1","canonical IPv6");
    for (const char *bad : {""," ",".","*.site.com","a..b","https://a.com","a.com:443","a.com/path",
            "one two","-example.com","example-.com","foo@example.com","foo;bar","bad?query","example#frag"}) {
        check(GuardRules::normalize(bad).empty(),bad);
    }
    check(GuardRules::normalize(string(64,'x') + ".test").empty(),"oversize domain label");
    check(guard.privacySignal && guard.trackerCount() >= 40,"GPC and tracker coverage");
    guard.trackerExceptions.insert("cdn.doubleclick.net");
    check(guard.check("https://cdn.doubleclick.net/path") == GuardBlock::None,"exact tracker exception");
    check(guard.check("https://other.cdn.doubleclick.net/") == GuardBlock::Tracker,"no propagation");
    guard.domains.insert("doubleclick.net");
    check(guard.check("https://cdn.doubleclick.net/") == GuardBlock::Domain,"deny wins");
    guard.domains.clear();
    guard.httpsOnly = true;
    check(guard.check("http://cdn.doubleclick.net/") == GuardBlock::Insecure,"HTTPS wins");
    guard.privacySignal = false;
    guard.trackers = false;
    guard.httpsOnly = true;
    guard.domains = {"blocked.test","::1","xn--bcher-kva.example"};
    check(guard.check("https://doubleclick.net/") == GuardBlock::None,"tracker list optional");
    check(guard.check("http://localhost:3000") == GuardBlock::Insecure,"HTTPS-only applies to local services");
    check(guard.check("http://example.org/") == GuardBlock::Insecure,"HTTPS-only");
    check(guard.check("https://blocked.test/") == GuardBlock::Domain,"exact user domain");
    check(guard.check("https://sub.blocked.test:8080/") == GuardBlock::Domain,"user subdomain");
    check(guard.check("https://notblocked.test/") == GuardBlock::None,"user domain suffix boundary");
    check(guard.check("https://[::1]:8443/") == GuardBlock::Domain,"IPv6 user rule");
    check(guard.check("https://bücher.example/") == GuardBlock::Domain,"IDN user rule");
    GuardRules copy;
    auto *serialized = g_variant_ref_sink(guard.serialize());
    copy.update(serialized);
    g_variant_unref(serialized);
    check(copy.httpsOnly && !copy.trackers && copy.domains == guard.domains,"web process settings");
    check(!copy.privacySignal && copy.trackerExceptions == guard.trackerExceptions,"IPC exception and signal");
    Library lib;
    lib.guard = guard;
    check(lib.shortcuts.size()==5 && lib.history.empty(),"first launch");
    lib.clock=false;
    lib.engine=1;
    lib.shortcuts.clear();
    lib.favorites.push_back({"A;\nB","https://example.org/"});
    lib.remember({"old","https://example.org/"});
    lib.remember({"new","https://example.org/"});
    lib.remember({"bad","file:///tmp/never"});
    Library saved;
    check(saved.guard.httpsOnly && !saved.guard.trackers && saved.guard.domains == guard.domains,
        "guard preference persistence");
    check(!saved.guard.privacySignal && saved.guard.trackerExceptions == guard.trackerExceptions,"privacy settings saved");
    check(saved.history.size()==1 && saved.history.front().name=="new","no duplicate visits");
    check(saved.favorite("https://example.org/") && saved.favorites.front().name=="A;\nB","bookmark persistence");
    check(!saved.clock && saved.engine==1 && saved.shortcuts.empty(),"preference persistence");
    string dir = string(temp)+"/seven-browser";
    g_remove((dir+"/perfil.ini").c_str()); g_rmdir(dir.c_str()); g_rmdir(temp); g_free(temp);
    if (!failures) std::cout << "Seven Browser navigation and profile tests passed\n";
    return failures ? 1 : 0;
}
