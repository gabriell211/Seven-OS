#pragma once
#include "navigation.hpp"
#include "download.hpp"
#include "widgets.hpp"
#include <webkit2/webkit2.h>
#include <memory>
#include <vector>

class Browser;
struct Tab {
    Browser *owner;
    Widget chip{}, caption{}, favicon{}, body{}, error{}, notice{}, blockedPage{}, blockedHost{}, blockedReason{};
    WebKitWebView *view{};
    string uri, draft, title = "Nova aba";
    bool home = true, failed = false, guardReady = false, guardDenied = false;
    unsigned blocked = 0, customBlocked = 0, trackersBlocked = 0, httpBlocked = 0;
};
struct Transfer {
    string name, status;
    bool failed = false;
    GWeakRef parent, indicator;
    std::shared_ptr<Download> file;
    explicit Transfer(Widget window) {
        g_weak_ref_init(&parent,window);
        g_weak_ref_init(&indicator,nullptr);
    }
    ~Transfer() {
        g_weak_ref_clear(&parent);
        g_weak_ref_clear(&indicator);
    }
    void update(const string &text);
};
class Browser {
public:
    explicit Browser(GtkApplication *app, bool privateMode);
    ~Browser();
    void add(const string &url = {});
    void activate(Tab *tab);
    void open(const string &input);
    void refresh();
    void close(Tab *tab);
    void present();
    void syncLibrary();
    Widget window{};
    bool incognito;
    std::vector<std::shared_ptr<Transfer>> transfers;
private:
    GtkApplication *app;
    WebKitWebContext *context;
    Library &library;
    std::vector<std::unique_ptr<Tab>> tabs;
    Tab *current{};
    std::vector<string> closed;
    Widget root{}, tabBar{}, tabScroll{}, pages{}, home{}, address{}, back{}, forward{}, reload{}, star{}, site{}, guardBtn{}, guardBadge{},
        menuBtn{}, findBox{}, findEntry{}, bar{}, homeEntry{}, provider{}, shortcuts{}, timeText{}, dateText{},
        wallpaper{}, info{}, pop{}, favoriteBtn{}, downloadsBtn{}, tabsBtn{}, privateTag{};
    GdkPixbuf *landscape{};
    guint timer{}, messageTimer{};
    bool fullscreen = false;
    void layout();
    void setupWeb(Tab *tab);
    void buildHome();
    void updateTime();
    void customize(Widget anchor);
    void editLink(Widget anchor, int index);
    Widget panel(Widget anchor, const string &title);
    void dismiss();
    void menu();
    void links(bool bookmarks);
    void mark();
    void downloads();
    void watchDownloads();
    static void finishDownload(std::shared_ptr<Transfer> item);
    void searchPage();
    void siteDetails();
    void guardPanel();
    bool applyGuard(const GuardRules &rules);
    void guardBlock(Tab *tab, const string &uri, GuardBlock reason);
    void guardCount(Tab *tab, GuardBlock reason);
    void message(const string &text);
    void zoom(double amount);
    void fullScreen();
    void goHome();
    void selectRelative(int step);
    bool shortcut(GdkEventKey *e);
    friend struct Tab;
};
void spawn(GtkApplication *app, bool privateMode = false, const string &url = {});
