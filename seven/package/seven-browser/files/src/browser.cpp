#include "browser.hpp"
#include <algorithm>
#include <iterator>
#ifdef GDK_WINDOWING_WAYLAND
#include <gdk/gdkwayland.h>
#endif

static Library &profile() {
    static Library shared;
    return shared;
}

void spawn(GtkApplication *app, bool priv, const string &url) {
    Browser *browser = new Browser(app, priv);
    browser->add(url);
    browser->present();
}

Browser::Browser(GtkApplication *application, bool priv)
    : incognito(priv), app(application), library(profile()) {
    window = gtk_application_window_new(app);
    g_object_set_data(G_OBJECT(window), "browser", this);
    // Seven's Wayland compositor draws the frame and window controls.
#ifdef GDK_WINDOWING_WAYLAND
    if (GDK_IS_WAYLAND_DISPLAY(gtk_widget_get_display(window)) &&
        g_strcmp0(g_getenv("XDG_CURRENT_DESKTOP"),"Seven") == 0) {
        gtk_window_set_decorated(GTK_WINDOW(window),FALSE);
    }
#endif
    gtk_window_set_default_size(GTK_WINDOW(window), 1280, 800);
    gtk_window_set_position(GTK_WINDOW(window), GTK_WIN_POS_CENTER);
    gtk_window_set_icon_name(GTK_WINDOW(window),"seven-browser");
    css(window, "browser");
    css(window, "private", priv);
    context = priv ? webkit_web_context_new_ephemeral() :
        WEBKIT_WEB_CONTEXT(g_object_ref(webkit_web_context_get_default()));
    if (!g_object_get_data(G_OBJECT(context),"initialized")) {
        webkit_web_context_set_sandbox_enabled(context, TRUE);
        // Only expose the installed extension directory, never the user profile.
        if (!g_str_has_prefix(SEVEN_GUARD_DIR,"/usr/") && g_file_test(SEVEN_GUARD_DIR,G_FILE_TEST_IS_DIR))
            webkit_web_context_add_path_to_sandbox(context,SEVEN_GUARD_DIR,TRUE);
        g_signal_connect(context,"initialize-web-extensions",G_CALLBACK(+[](WebKitWebContext *ctx,gpointer) {
            webkit_web_context_set_web_extensions_directory(ctx,SEVEN_GUARD_DIR);
            auto *data = g_variant_ref_sink(profile().guard.serialize());
            webkit_web_context_set_web_extensions_initialization_user_data(ctx,data);
            g_variant_unref(data);
        }),nullptr);
        auto *manager = webkit_web_context_get_website_data_manager(context);
        webkit_website_data_manager_set_itp_enabled(manager, TRUE);
        webkit_website_data_manager_set_tls_errors_policy(manager, WEBKIT_TLS_ERRORS_POLICY_FAIL);
        if (!priv) {
            string dir = string(g_get_user_data_dir()) + "/seven-browser";
            g_mkdir_with_parents(dir.c_str(), 0700);
            webkit_web_context_set_favicon_database_directory(context,(dir + "/icons").c_str());
            webkit_cookie_manager_set_persistent_storage(webkit_web_context_get_cookie_manager(context),
                (dir + "/cookies.sqlite").c_str(), WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE);
        }
        g_object_set_data(G_OBJECT(context),"initialized",GINT_TO_POINTER(1));
    }
    layout();
    watchDownloads();
    g_signal_connect(window, "key-press-event", G_CALLBACK(+[](Widget, GdkEventKey *e, gpointer p)->gboolean {
        return static_cast<Browser*>(p)->shortcut(e);
    }), this);
    g_signal_connect(window, "destroy", G_CALLBACK(+[](Widget w, gpointer p) {
        auto *browser = static_cast<Browser *>(p);
        g_object_set_data(G_OBJECT(w), "browser", nullptr);
        // Timers can run before the deferred destructor, after labels are gone.
        g_clear_handle_id(&browser->timer,g_source_remove);
        g_clear_handle_id(&browser->messageTimer,g_source_remove);
        g_signal_handlers_disconnect_by_data(browser->context,browser);
        for (auto &tab : browser->tabs) if (tab->view) g_signal_handlers_disconnect_by_data(tab->view,tab.get());
        browser->dismiss();
        // Keep the owner alive until all child widgets finish destruction.
        g_idle_add(+[](gpointer b)->gboolean { delete static_cast<Browser *>(b); return G_SOURCE_REMOVE; }, browser);
    }), this);
}

Browser::~Browser() {
    if (landscape) g_object_unref(landscape);
    g_object_unref(context);
}

void Browser::layout() {
    root = box(true);
    gtk_container_add(GTK_CONTAINER(window), root);
    Widget row = box(false,6,"tab-strip");
    pack(root, row);
    Widget logo = box(false,6,"brand");
    pack(logo, icon("seven",27));
    pack(logo, label("Seven","wordmark"));
    pack(row,logo);
    tabScroll = gtk_scrolled_window_new(nullptr,nullptr);
    auto *scrolled = GTK_SCROLLED_WINDOW(tabScroll);
    gtk_scrolled_window_set_policy(scrolled,GTK_POLICY_EXTERNAL,GTK_POLICY_NEVER);
    gtk_scrolled_window_set_propagate_natural_width(scrolled, TRUE);
    gtk_scrolled_window_set_min_content_width(scrolled, 100);
    tabBar = box(false,4);
    gtk_container_add(GTK_CONTAINER(tabScroll),tabBar);
    pack(row, tabScroll);
    pack(row,tool("plus","Nova aba  Ctrl+T",[this]{ add(); },20));
    pack(row,box(),true);
    if (incognito) {
        privateTag = box(false,6,"private-tag");
        pack(privateTag,icon("private",17,"#d2c3ff"));
        pack(privateTag,label("Privada"));
        pack(row,privateTag);
    }
    tabsBtn = tool("down","Ver todas as abas",[this]{
        auto *content = panel(tabsBtn,"Abas abertas");
        for (const auto &ptr : tabs) {
            auto *t = ptr.get();
            auto *text = label(t->title,nullptr,0);
            gtk_label_set_ellipsize(GTK_LABEL(text),PANGO_ELLIPSIZE_END);
            gtk_label_set_max_width_chars(GTK_LABEL(text),32);
            pack(content,button(text,t->title,[this,t]{dismiss(); activate(t);},"row"));
        }
        gtk_widget_show_all(pop);
    });
    pack(row,tabsBtn);

    Widget nav = box(false,4,"nav");
    pack(root,nav);
    back = tool("left","Voltar  Alt+←",[this]{
        if (current->view && webkit_web_view_can_go_back(current->view)) webkit_web_view_go_back(current->view);
    });
    forward = tool("right","Avançar  Alt+→",[this]{webkit_web_view_go_forward(current->view);});
    reload = tool("reload","Recarregar  Ctrl+R",[this]{
        if (current->home) return;
        if (current->failed) open(current->uri);
        else if (webkit_web_view_is_loading(current->view)) webkit_web_view_stop_loading(current->view);
        else webkit_web_view_reload(current->view);
    });
    for (auto *w : {back,forward,reload}) pack(nav,w);
    pack(nav,tool("home","Página inicial  Alt+Home",[this]{goHome();}));
    Widget omni = box(false,3,"omni");
    pack(nav,omni,true);
    site = tool("search","Informações do site",[this]{siteDetails();},16);
    pack(omni,site);
    address = gtk_entry_new();
    gtk_entry_set_placeholder_text(GTK_ENTRY(address),"Pesquisar ou digitar um endereço");
    gtk_entry_set_width_chars(GTK_ENTRY(address),8);
    gtk_entry_set_max_length(GTK_ENTRY(address),8192);
    tip(address,"Barra de endereços  Ctrl+L");
    event(address,[this]{ open(entryText(address)); },"activate");
    pack(omni,address,true);
    star = tool("star","Adicionar aos favoritos  Ctrl+D",[this]{mark();},17);
    pack(omni,star);
    auto *shield = box(false,3);
    pack(shield,icon("shield",20,"#73ead9"));
    guardBadge = label("","guard-badge");
    pack(shield,guardBadge);
    guardBtn = button(shield,"Seven Guard  Ctrl+Shift+G",[this]{guardPanel();},"guard-button");
    pack(nav,guardBtn);
    pack(nav,gtk_separator_new(GTK_ORIENTATION_VERTICAL));
    downloadsBtn = tool("download","Downloads  Ctrl+J",[this]{ downloads(); });
    favoriteBtn = tool("bookmark","Favoritos  Ctrl+B",[this]{ links(true); });
    menuBtn = tool("menu","Menu do Seven Browser",[this]{menu();},19);
    for (auto *w : {downloadsBtn,favoriteBtn,menuBtn}) pack(nav,w);
    bar = gtk_progress_bar_new();
    pack(root,bar);
    findBox = box(false,4,"find");
    pack(root,findBox);
    pack(findBox,box(),true);
    findEntry = gtk_entry_new();
    gtk_entry_set_placeholder_text(GTK_ENTRY(findEntry),"Encontrar na página");
    event(findEntry,[this]{searchPage();},"changed");
    event(findEntry,[this]{webkit_find_controller_search_next(webkit_web_view_get_find_controller(current->view));},"activate");
    pack(findBox,findEntry);
    pack(findBox,tool("up","Anterior",[this]{
        webkit_find_controller_search_previous(webkit_web_view_get_find_controller(current->view));}));
    pack(findBox,tool("down","Próxima",[this]{
        webkit_find_controller_search_next(webkit_web_view_get_find_controller(current->view));}));
    pack(findBox,tool("close","Fechar busca",[this]{
        webkit_find_controller_search_finish(webkit_web_view_get_find_controller(current->view));
        gtk_widget_hide(findBox);
    }));
    Widget overlay = gtk_overlay_new();
    pack(root,overlay,true);
    pages = gtk_stack_new();
    gtk_container_add(GTK_CONTAINER(overlay),pages);
    buildHome();
    info = label("","notice");
    gtk_widget_set_valign(info,GTK_ALIGN_END);
    gtk_widget_set_halign(info,GTK_ALIGN_CENTER);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay),info);
    gtk_widget_show_all(root);
    for (Widget w : {bar,findBox,info}) gtk_widget_hide(w);
    syncLibrary();
}

void Browser::present() {
    gtk_window_present(GTK_WINDOW(window));
    if (current->home) gtk_widget_grab_focus(wallpaper);
}

void Browser::add(const string &url) {
    auto tab = std::make_unique<Tab>();
    Tab *t = tab.get();
    t->owner = this;
    t->chip = box(false,0,"tab");
    auto *name = box(false,8);
    t->favicon = icon("globe",16,"#91caff");
    pack(name,t->favicon);
    t->caption = label(t->title,"caption",0);
    gtk_label_set_ellipsize(GTK_LABEL(t->caption),PANGO_ELLIPSIZE_END);
    gtk_label_set_width_chars(GTK_LABEL(t->caption),15);
    gtk_label_set_max_width_chars(GTK_LABEL(t->caption),15);
    pack(name,t->caption,true);
    auto *select = button(name,"Selecionar aba",[this,t]{activate(t);},"tab-open");
    pack(t->chip,select,true);
    pack(t->chip,tool("close","Fechar aba  Ctrl+W",[this,t]{close(t);},14));
    pack(tabBar,t->chip);
    gtk_widget_show_all(t->chip);
    tabs.push_back(std::move(tab));
    activate(t);
    if (!url.empty()) open(url);
}

void Browser::activate(Tab *tab) {
    dismiss();
    if (current && current != tab) {
        if (current->home) current->draft = entryText(homeEntry);
        css(current->chip,"selected",false);
        if (current->view) webkit_find_controller_search_finish(webkit_web_view_get_find_controller(current->view));
    }
    gtk_widget_hide(findBox);
    current = tab;
    css(tab->chip,"selected");
    gtk_stack_set_visible_child(GTK_STACK(pages), tab->home ? home : tab->body);
    if (tab->home) {
        syncLibrary();
        gtk_entry_set_text(GTK_ENTRY(homeEntry),tab->draft.c_str());
        gtk_editable_set_position(GTK_EDITABLE(homeEntry),-1);
        gtk_widget_grab_focus(wallpaper);
    } else gtk_widget_grab_focus(GTK_WIDGET(tab->view));
    refresh();
    gtk_entry_set_text(GTK_ENTRY(address),tab->uri.c_str());
    gtk_widget_add_tick_callback(tabBar, +[](Widget, GdkFrameClock*, gpointer p)->gboolean {
        auto *b = static_cast<Browser *>(p);
        GtkAllocation r;
        gtk_widget_get_allocation(b->current->chip,&r);
        auto *adjust = gtk_scrolled_window_get_hadjustment(GTK_SCROLLED_WINDOW(b->tabScroll));
        gtk_adjustment_clamp_page(adjust,r.x,r.x+r.width);
        return G_SOURCE_REMOVE;
    },this,nullptr);
}

void Browser::close(Tab *tab) {
    auto it = std::find_if(tabs.begin(),tabs.end(),[tab](const auto &t){return tab == t.get();});
    if (it == tabs.end()) return;
    if (tabs.size() == 1) { gtk_window_close(GTK_WINDOW(window)); return; }
    if (!incognito && !tab->home && webAddress(tab->uri)) {
        if (closed.size() >= 20) closed.erase(closed.begin());
        closed.push_back(tab->uri);
    }
    if (current == tab) activate(it == tabs.begin() ? (it+1)->get() : (it-1)->get());
    if (tab->view) {
        g_signal_handlers_disconnect_by_data(tab->view,tab);
        gtk_widget_destroy(tab->body);
    }
    gtk_widget_destroy(tab->chip);
    tabs.erase(it);
}

void Browser::goHome() {
    if (!current->home) add();
    else activate(current);
}

void Browser::open(const string &input) {
    const string url = resolve(input,library.engine);
    if (url.empty()) { message("Digite uma busca ou um endereço HTTP ou HTTPS válido."); return; }
    dismiss();
    if (!g_file_test(SEVEN_GUARD_DIR "/seven-guard.so",G_FILE_TEST_IS_REGULAR)) {
        message("O módulo Seven Guard está ausente. Reinstale o Seven Browser.");
        return;
    }
    if (!current->view) setupWeb(current);
    current->home = false;
    current->uri = url;
    current->failed = false;
    current->guardDenied = false;
    const auto denied = library.guard.check(url);
    if (denied != GuardBlock::None) {
        webkit_web_view_stop_loading(current->view);
        guardBlock(current,url,denied);
        return;
    }
    current->title = hostOf(url);
    setText(current->caption,current->title);
    gtk_stack_set_visible_child(GTK_STACK(pages),current->body);
    gtk_stack_set_visible_child(GTK_STACK(current->body),GTK_WIDGET(current->view));
    gtk_widget_grab_focus(GTK_WIDGET(current->view));
    gtk_entry_set_text(GTK_ENTRY(address),url.c_str());
    webkit_web_view_load_uri(current->view,url.c_str());
    refresh();
}

void Browser::guardCount(Tab *tab, GuardBlock reason) {
    if (tab->blocked >= 100) return;
    switch (reason) {
        case GuardBlock::Domain: ++tab->customBlocked; break;
        case GuardBlock::Tracker: ++tab->trackersBlocked; break;
        case GuardBlock::Insecure: ++tab->httpBlocked; break;
        default: return;
    }
    ++tab->blocked;
    if (current == tab) {
        setText(guardBadge,tab->blocked >= 100 ? "99+" : std::to_string(tab->blocked));
        gtk_widget_show(guardBadge);
    }
}

void Browser::guardBlock(Tab *tab, const string &uri, GuardBlock reason) {
    guardCount(tab,reason);
    tab->uri = uri;
    tab->failed = tab->guardDenied = true;
    tab->title = "Bloqueado pelo Seven Guard";
    setText(tab->caption,tab->title);
    tip(tab->caption,tab->title);
    string why = reason == GuardBlock::Insecure ? "O modo Somente HTTPS bloqueou esta conexão HTTP."
        : reason == GuardBlock::Tracker ? "Este domínio está na lista de rastreadores."
        : "Este domínio está na sua lista de bloqueio.";
    setText(tab->blockedHost,hostOf(uri));
    setText(tab->blockedReason,why);
    gtk_stack_set_visible_child(GTK_STACK(tab->body),tab->blockedPage);
    if (current == tab) {
        gtk_stack_set_visible_child(GTK_STACK(pages),tab->body);
        gtk_entry_set_text(GTK_ENTRY(address),uri.c_str());
        gtk_widget_grab_focus(guardBtn);
        refresh();
    }
}

void Browser::setupWeb(Tab *t) {
    t->body = gtk_stack_new();
    gtk_container_add(GTK_CONTAINER(pages),t->body);
    t->view = WEBKIT_WEB_VIEW(webkit_web_view_new_with_context(context));
    auto *settings = webkit_web_view_get_settings(t->view);
    webkit_settings_set_enable_write_console_messages_to_stdout(settings,FALSE);
    webkit_settings_set_javascript_can_open_windows_automatically(settings,FALSE);
    webkit_settings_set_enable_webaudio(settings,TRUE);
    webkit_settings_set_media_playback_requires_user_gesture(settings,TRUE);
    webkit_settings_set_enable_fullscreen(settings,TRUE);
    gtk_container_add(GTK_CONTAINER(t->body),GTK_WIDGET(t->view));
    t->error = box(true,14,"error-page");
    gtk_widget_set_valign(t->error,GTK_ALIGN_CENTER);
    gtk_widget_set_halign(t->error,GTK_ALIGN_CENTER);
    pack(t->error,icon("globe",44,"#86c5fe"));
    pack(t->error,label("A página não abriu","error-title"));
    t->notice = label("");
    gtk_label_set_line_wrap(GTK_LABEL(t->notice),TRUE);
    gtk_label_set_max_width_chars(GTK_LABEL(t->notice),52);
    gtk_label_set_justify(GTK_LABEL(t->notice),GTK_JUSTIFY_CENTER);
    pack(t->error,t->notice);
    auto *retry = button(label("Tentar novamente"),"",[this,t]{open(t->uri);},"primary");
    gtk_widget_set_halign(retry, GTK_ALIGN_CENTER);
    pack(t->error,retry);
    gtk_container_add(GTK_CONTAINER(t->body),t->error);

    t->blockedPage = box(true,14,"guard-page");
    gtk_widget_set_valign(t->blockedPage,GTK_ALIGN_CENTER);
    gtk_widget_set_halign(t->blockedPage,GTK_ALIGN_CENTER);
    pack(t->blockedPage,icon("shield",52,"#7cebdd"));
    pack(t->blockedPage,label("Seven Guard","guard-brand"));
    pack(t->blockedPage,label("Acesso bloqueado","guard-heading"));
    t->blockedHost = label("","guard-host");
    gtk_label_set_max_width_chars(GTK_LABEL(t->blockedHost),36);
    gtk_label_set_ellipsize(GTK_LABEL(t->blockedHost),PANGO_ELLIPSIZE_MIDDLE);
    t->blockedReason = label("","guard-reason");
    gtk_label_set_max_width_chars(GTK_LABEL(t->blockedReason),44);
    gtk_label_set_line_wrap(GTK_LABEL(t->blockedReason),TRUE);
    gtk_label_set_justify(GTK_LABEL(t->blockedReason),GTK_JUSTIFY_CENTER);
    pack(t->blockedPage,t->blockedHost);
    pack(t->blockedPage,t->blockedReason);
    auto *actions = box(false,8,"guard-actions");
    gtk_widget_set_halign(actions,GTK_ALIGN_CENTER);
    pack(actions,button(label("Tentar novamente"),"Tentar novamente",[this,t]{open(t->uri);},"guard-retry"));
    pack(actions,button(label("Ver regras"),"Ver regras do Seven Guard",[this]{guardPanel();},"guard-rules"));
    pack(t->blockedPage,actions);
    gtk_container_add(GTK_CONTAINER(t->body),t->blockedPage);
    gtk_widget_show_all(t->body);
    g_signal_connect(t->view,"user-message-received",G_CALLBACK(+[](WebKitWebView*,WebKitUserMessage *msg,gpointer p)->gboolean {
        auto *tab = static_cast<Tab*>(p);
        const char *name = webkit_user_message_get_name(msg);
        if (!g_strcmp0(name,"seven-guard-ready")) tab->guardReady = true;
        else if (!g_strcmp0(name,"seven-guard-block")) {
            auto *value = webkit_user_message_get_parameters(msg);
            if (value && g_variant_is_of_type(value,G_VARIANT_TYPE_UINT32))
                tab->owner->guardCount(tab,static_cast<GuardBlock>(g_variant_get_uint32(value)));
        }
        else return FALSE;
        return TRUE;
    }),t);
    g_signal_connect(t->view,"load-changed",G_CALLBACK(+[](WebKitWebView *view, WebKitLoadEvent state, gpointer p){
        auto *tab = static_cast<Tab*>(p);
        auto *b = tab->owner;
        if (state == WEBKIT_LOAD_STARTED) {
            tab->failed = tab->guardDenied = false;
            gtk_stack_set_visible_child(GTK_STACK(tab->body),GTK_WIDGET(view));
        }
        auto *uri = webkit_web_view_get_uri(view);
        if (uri && !tab->failed) tab->uri = webAddress(uri) ? uri : "about:blank";
        if (state == WEBKIT_LOAD_COMMITTED && !tab->failed) {
            tab->title = hostOf(tab->uri);
            setText(tab->caption,tab->title);
        }
        if (state == WEBKIT_LOAD_FINISHED && !tab->failed && !b->incognito && uri && webAddress(uri))
            b->library.remember({tab->title,uri});
        if (b->current == tab) b->refresh();
    }),t);
    g_signal_connect(t->view,"notify::favicon",G_CALLBACK(+[](WebKitWebView *view,GParamSpec*,gpointer p) {
        auto *tab = static_cast<Tab*>(p);
        auto *surface = webkit_web_view_get_favicon(view);
        if (!surface || cairo_surface_get_type(surface) != CAIRO_SURFACE_TYPE_IMAGE) {
            auto *placeholder = icon("globe",16,"#91caff");
            g_object_ref_sink(placeholder);
            gtk_image_set_from_pixbuf(GTK_IMAGE(tab->favicon),gtk_image_get_pixbuf(GTK_IMAGE(placeholder)));
            g_object_unref(placeholder);
            return;
        }
        const int w = cairo_image_surface_get_width(surface);
        const int h = cairo_image_surface_get_height(surface);
        if (w <= 0 || h <= 0 || w > 1024 || h > 1024) return;
        auto *source = gdk_pixbuf_get_from_surface(surface,0,0,w,h);
        if (!source) return;
        auto *scaled = gdk_pixbuf_scale_simple(source,16,16,GDK_INTERP_BILINEAR);
        gtk_image_set_from_pixbuf(GTK_IMAGE(tab->favicon),scaled);
        if (scaled) g_object_unref(scaled);
        g_object_unref(source);
    }),t);
    g_signal_connect(t->view,"notify::title",G_CALLBACK(+[](WebKitWebView *view, GParamSpec*, gpointer p) {
        auto *tab = static_cast<Tab*>(p);
        const char *title = webkit_web_view_get_title(view);
        if (!tab->guardDenied && title && *title) {
            gchar *shortTitle = g_utf8_substring(title,0,std::min<glong>(g_utf8_strlen(title,-1),180));
            tab->title = shortTitle;
            g_free(shortTitle);
            setText(tab->caption,tab->title);
            tip(tab->caption,tab->title);
            if (tab == tab->owner->current) tab->owner->refresh();
        }
    }),t);
    g_signal_connect(t->view,"notify::uri",G_CALLBACK(+[](WebKitWebView *view, GParamSpec*, gpointer p){
        auto *tab = static_cast<Tab*>(p);
        const char *uri = webkit_web_view_get_uri(view);
        if (uri && !tab->failed) {
            tab->uri = webAddress(uri) ? uri : "about:blank";
            if (tab == tab->owner->current) tab->owner->refresh();
        }
    }),t);
    g_signal_connect(t->view,"notify::estimated-load-progress",G_CALLBACK(+[](WebKitWebView *view, GParamSpec*, gpointer p) {
        auto *tab = static_cast<Tab*>(p);
        Browser *b = tab->owner;
        if (b->current == tab) gtk_progress_bar_set_fraction(GTK_PROGRESS_BAR(b->bar),
            webkit_web_view_get_estimated_load_progress(view));
    }),t);
    g_signal_connect(t->view,"load-failed",G_CALLBACK(+[](WebKitWebView*, WebKitLoadEvent,
        const gchar *uri, GError *err, gpointer p)->gboolean {
        if (g_error_matches(err, WEBKIT_NETWORK_ERROR, WEBKIT_NETWORK_ERROR_CANCELLED) ||
            g_error_matches(err, WEBKIT_POLICY_ERROR, WEBKIT_POLICY_ERROR_FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE))
            return TRUE;
        auto *tab = static_cast<Tab*>(p);
        if (tab->guardDenied) return TRUE;
        tab->failed = true;
        if (uri && webAddress(uri)) tab->uri = uri;
        setText(tab->notice,"Confira o endereço e sua conexão.\n" + string(err->message));
        gtk_stack_set_visible_child(GTK_STACK(tab->body),tab->error);
        if (tab->owner->current == tab) tab->owner->refresh();
        return TRUE;
    }),t);
    g_signal_connect(t->view,"web-process-terminated",G_CALLBACK(+[](WebKitWebView*,WebKitWebProcessTerminationReason,gpointer p) {
        auto *tab = static_cast<Tab*>(p);
        tab->failed = true;
        tab->guardReady = false;
        setText(tab->notice,"O processo da página foi interrompido.");
        gtk_stack_set_visible_child(GTK_STACK(tab->body),tab->error);
        if (tab->owner->current == tab) tab->owner->refresh();
    }),t);
    g_signal_connect(t->view,"decide-policy",G_CALLBACK(+[](WebKitWebView *view, WebKitPolicyDecision *decision,
        WebKitPolicyDecisionType type, gpointer p)->gboolean {
        auto *tab = static_cast<Tab*>(p);
        if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE) {
            auto *response = WEBKIT_RESPONSE_POLICY_DECISION(decision);
            if (webkit_response_policy_decision_is_main_frame_main_resource(response) &&
                !webkit_response_policy_decision_is_mime_type_supported(response)) {
                webkit_policy_decision_download(decision);
                return TRUE;
            }
            return FALSE;
        }
        auto *action = webkit_navigation_policy_decision_get_navigation_action(WEBKIT_NAVIGATION_POLICY_DECISION(decision));
        const char *uri = webkit_uri_request_get_uri(webkit_navigation_action_get_request(action));
        if (!uri) return FALSE;
        if (!g_ascii_strncasecmp(uri, "mailto:", 7)) {
            // Never turn page redirects or script-initiated navigation into a
            // desktop launch. The handler must always open an editable draft.
            if (webkit_navigation_action_is_user_gesture(action) &&
                webkit_navigation_action_get_navigation_type(action) == WEBKIT_NAVIGATION_TYPE_LINK_CLICKED &&
                !webkit_navigation_action_is_redirect(action) && strlen(uri) <= 8192 &&
                !strpbrk(uri, "\r\n")) {
                if (!g_app_info_launch_default_for_uri(uri, nullptr, nullptr))
                    tab->owner->message("Não foi possível abrir o aplicativo de e-mail.");
            }
            webkit_policy_decision_ignore(decision);
            return TRUE;
        }
        if (type == WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION ||
            webkit_navigation_action_get_mouse_button(action) == 2 ||
            (webkit_navigation_action_get_modifiers(action) & GDK_CONTROL_MASK)) {
            if (webkit_navigation_action_is_user_gesture(action) && webAddress(uri)) tab->owner->add(uri);
            webkit_policy_decision_ignore(decision);
            return TRUE;
        }
        const auto reason = tab->owner->library.guard.check(uri);
        if (reason != GuardBlock::None) {
            // Do not replace the entire page for an embedded frame.
            if (!g_strcmp0(webkit_web_view_get_uri(view),uri) || webkit_navigation_action_is_user_gesture(action))
                tab->owner->guardBlock(tab,uri,reason);
            else {
                tab->owner->guardCount(tab,reason);
                if (tab->owner->current == tab) tab->owner->message("Seven Guard bloqueou um endereço nesta aba.");
            }
            webkit_policy_decision_ignore(decision);
            return TRUE;
        }
        if (webAddress(uri) || g_str_has_prefix(uri,"about:blank") || g_str_has_prefix(uri,"blob:") ||
            g_str_has_prefix(uri,"about:srcdoc") || g_str_has_prefix(uri,"data:")) return FALSE;
        webkit_policy_decision_ignore(decision);
        return TRUE;
    }),t);
}

void Browser::refresh() {
    show(guardBadge,current->blocked > 0);
    setText(guardBadge,current->blocked >= 100 ? "99+" : std::to_string(current->blocked));
    auto *v = current->view;
    bool page = v && !current->home;
    bool busy = page && webkit_web_view_is_loading(v) && !current->failed;
    gtk_widget_set_sensitive(back, page && webkit_web_view_can_go_back(v));
    gtk_widget_set_sensitive(forward, page && webkit_web_view_can_go_forward(v));
    gtk_widget_set_sensitive(reload, page);
    gtk_widget_set_sensitive(star, page && !current->failed && webAddress(current->uri));
    replace(reload,icon(busy ? "close" : "reload",18));
    tip(reload,busy ? "Parar  Esc" : "Recarregar  Ctrl+R");
    bool saved = page && library.favorite(current->uri);
    replace(star,icon(saved ? "saved" : "star",17,saved ? "#8de8d8" : "#cdd6eb"));
    tip(star,saved ? "Remover dos favoritos  Ctrl+D" : "Adicionar aos favoritos  Ctrl+D");
    GTlsCertificateFlags errors{};
    GTlsCertificate *certificate = nullptr;
    bool secure = page && !busy && !current->failed && webkit_web_view_get_tls_info(v,&certificate,&errors) && !errors;
    replace(site,icon(page ? (secure ? "lock" : "info") : "search",16,secure ? "#77e4d7" : "#b6c3de"));
    if (!gtk_widget_has_focus(address)) gtk_entry_set_text(GTK_ENTRY(address),current->uri.c_str());
    show(bar,busy);
    string title = current->title + (incognito ? " — Seven Browser · Privada" : " — Seven Browser");
    gtk_window_set_title(GTK_WINDOW(window),title.c_str());
}

void Browser::message(const string &text) {
    if (messageTimer) g_source_remove(messageTimer);
    setText(info,text);
    gtk_widget_show(info);
    messageTimer = g_timeout_add(3200,+[](gpointer p)->gboolean {
        auto *b = static_cast<Browser*>(p);
        gtk_widget_hide(b->info);
        b->messageTimer = 0;
        return G_SOURCE_REMOVE;
    },this);
}

void Browser::searchPage() {
    if (!current->view) return;
    auto *find = webkit_web_view_get_find_controller(current->view);
    string query = entryText(findEntry);
    if (query.empty()) webkit_find_controller_search_finish(find);
    else webkit_find_controller_search(find,query.c_str(),
        WEBKIT_FIND_OPTIONS_CASE_INSENSITIVE | WEBKIT_FIND_OPTIONS_WRAP_AROUND,1000);
}
void Browser::zoom(double delta) {
    if (!current->view) return;
    double scale = delta == 0 ? 1.0 :
        std::clamp(webkit_web_view_get_zoom_level(current->view) + delta,0.3,3.0);
    webkit_web_view_set_zoom_level(current->view,scale);
    message("Zoom de " + std::to_string(static_cast<int>(scale*100 + 0.5)) + "%");
}
void Browser::fullScreen() {
    fullscreen = !fullscreen;
    if (fullscreen) gtk_window_fullscreen(GTK_WINDOW(window));
    else gtk_window_unfullscreen(GTK_WINDOW(window));
}
void Browser::selectRelative(int step) {
    for (int i = 0, n = static_cast<int>(tabs.size()); i < n; ++i) {
        if (tabs[i].get() == current) { activate(tabs[(i+step+n)%n].get()); return; }
    }
}
bool Browser::shortcut(GdkEventKey *e) {
    guint key = gdk_keyval_to_lower(e->keyval);
    bool shift = e->state & GDK_SHIFT_MASK;
    if (e->state & GDK_CONTROL_MASK) {
        switch (key) {
        case GDK_KEY_t:
            if (shift && !closed.empty()) {
                string url = closed.back();
                closed.pop_back();
                add(url);
            } else if (!shift) add();
            break;
        case GDK_KEY_w: close(current); break;
        case GDK_KEY_n: spawn(app,shift || incognito); break;
        case GDK_KEY_l:
            gtk_widget_grab_focus(address);
            gtk_editable_select_region(GTK_EDITABLE(address),0,-1); break;
        case GDK_KEY_d: mark(); break;
        case GDK_KEY_g: if (!shift) return false; guardPanel(); break;
        case GDK_KEY_h: links(false); break;
        case GDK_KEY_j: downloads(); break;
        case GDK_KEY_b: links(true); break;
        case GDK_KEY_f:
            if (current->home) return false;
            gtk_widget_show(findBox);
            gtk_widget_grab_focus(findEntry);
            gtk_editable_select_region(GTK_EDITABLE(findEntry),0,-1);
            searchPage(); break;
        case GDK_KEY_r: if (!current->home) gtk_button_clicked(GTK_BUTTON(reload)); break;
        case GDK_KEY_plus: case GDK_KEY_equal: case GDK_KEY_KP_Add: zoom(.1); break;
        case GDK_KEY_minus: case GDK_KEY_KP_Subtract: zoom(-.1); break;
        case GDK_KEY_0: zoom(0); break;
        case GDK_KEY_Tab: case GDK_KEY_ISO_Left_Tab: selectRelative(shift ? -1 : 1); break;
        default:
            if (key >= GDK_KEY_1 && key <= GDK_KEY_9) {
                size_t index = key == GDK_KEY_9 ? tabs.size()-1 : key - GDK_KEY_1;
                if (index < tabs.size()) activate(tabs[index].get());
            } else return false;
        }
    } else if (e->state & GDK_MOD1_MASK) {
        if (key == GDK_KEY_Left && !current->home) gtk_button_clicked(GTK_BUTTON(back));
        else if (key == GDK_KEY_Right && !current->home) gtk_button_clicked(GTK_BUTTON(forward));
        else if (key == GDK_KEY_Home) goHome();
        else return false;
    } else if (current->home && gtk_widget_has_focus(wallpaper) &&
               g_unichar_isprint(gdk_keyval_to_unicode(e->keyval))) {
        gtk_widget_grab_focus(homeEntry);
        return gtk_widget_event(homeEntry,reinterpret_cast<GdkEvent*>(e));
    } else if (key == GDK_KEY_F11) fullScreen();
    else if (key == GDK_KEY_F5 && !current->home) gtk_button_clicked(GTK_BUTTON(reload));
    else if (key == GDK_KEY_Escape) {
        if (pop && gtk_widget_get_visible(pop)) dismiss();
        else if (gtk_widget_get_visible(findBox)) {
            gtk_widget_hide(findBox);
            if (current->view) webkit_find_controller_search_finish(webkit_web_view_get_find_controller(current->view));
        } else if (gtk_widget_has_focus(address)) {
            gtk_entry_set_text(GTK_ENTRY(address),current->uri.c_str());
            gtk_widget_grab_focus(current->home ? homeEntry : GTK_WIDGET(current->view));
        } else if (current->view && webkit_web_view_is_loading(current->view)) webkit_web_view_stop_loading(current->view);
        else return false;
    } else return false;
    return true;
}
