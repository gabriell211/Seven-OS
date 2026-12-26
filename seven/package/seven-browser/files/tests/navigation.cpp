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
    Library lib;
    check(lib.shortcuts.size()==5 && lib.history.empty(),"first launch");
    lib.clock=false;
    lib.engine=1;
    lib.shortcuts.clear();
    lib.favorites.push_back({"A;\nB","https://example.org/"});
    lib.remember({"old","https://example.org/"});
    lib.remember({"new","https://example.org/"});
    lib.remember({"bad","file:///tmp/never"});
    Library saved;
    check(saved.history.size()==1 && saved.history.front().name=="new","no duplicate visits");
    check(saved.favorite("https://example.org/") && saved.favorites.front().name=="A;\nB","bookmark persistence");
    check(!saved.clock && saved.engine==1 && saved.shortcuts.empty(),"preference persistence");
    string dir = string(temp)+"/seven-browser";
    g_remove((dir+"/perfil.ini").c_str()); g_rmdir(dir.c_str()); g_rmdir(temp); g_free(temp);
    if (!failures) std::cout << "Seven Browser navigation and profile tests passed\n";
    return failures ? 1 : 0;
}
