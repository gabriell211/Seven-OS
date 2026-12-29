#include "browser.hpp"
#include <algorithm>

static Widget option(Widget list, const string &glyph, const string &title, const string &hint, Action fn) {
    auto *row = box(false,10);
    pack(row,icon(glyph,17));
    pack(row,label(title,nullptr,0),true);
    if (!hint.empty()) pack(row,label(hint,"muted"));
    auto *item = button(row,"",std::move(fn),"row");
    pack(list,item);
    return item;
}

static Widget detail(const string &text) {
    auto *w = label(text,"secondary",0);
    gtk_label_set_max_width_chars(GTK_LABEL(w),32);
    gtk_label_set_line_wrap(GTK_LABEL(w),TRUE);
    gtk_label_set_line_wrap_mode(GTK_LABEL(w),PANGO_WRAP_WORD_CHAR);
    return w;
}

void Browser::dismiss() {
    if (pop) {
        auto *previous = pop;
        pop = nullptr;
        gtk_widget_destroy(previous);
    }
}

Widget Browser::panel(Widget anchor,const string &title) {
    dismiss();
    pop = gtk_popover_new(anchor);
    css(pop,"seven-panel");
    g_signal_connect(pop,"destroy",G_CALLBACK(+[](Widget w,gpointer p){
        auto *b = static_cast<Browser*>(p);
        if (b->pop == w) b->pop = nullptr;
    }),this);
    gtk_popover_set_position(GTK_POPOVER(pop), GTK_POS_BOTTOM);
    auto *content = box(true,6,"panel-body");
    gtk_widget_set_size_request(content,280,-1);
    auto *head = box(false,8);
    pack(head,label(title,"heading",0),true);
    pack(head,tool("close","Fechar",[this]{ dismiss(); },15));
    pack(content,head);
    auto *scroll = gtk_scrolled_window_new(nullptr,nullptr);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scroll),GTK_POLICY_NEVER,GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_propagate_natural_height(GTK_SCROLLED_WINDOW(scroll),TRUE);
    gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scroll),
        std::clamp(gtk_widget_get_allocated_height(window)-175,170,460));
    auto *body = box(true,3);
    gtk_container_add(GTK_CONTAINER(scroll),body);
    pack(content,scroll,true);
    gtk_container_add(GTK_CONTAINER(pop),content);
    return body;
}

void Browser::menu() {
    auto *list = panel(menuBtn,"Seven Browser");
    option(list,"plus","Nova aba","Ctrl+T",[this]{add();});
    option(list,"window","Nova janela","Ctrl+N",[this]{dismiss(); spawn(app,incognito);});
    option(list,"private","Janela privada","Ctrl+Shift+N",[this]{dismiss(); spawn(app,true);});
    option(list,"shield","Seven Guard","Ctrl+Shift+G",[this]{guardPanel();});
    pack(list,line());
    option(list,"bookmark","Favoritos","Ctrl+B",[this]{links(true);});
    option(list,"history","Histórico","Ctrl+H",[this]{links(false);});
    option(list,"download","Downloads","Ctrl+J",[this]{downloads();});
    pack(list,line());
    if (!current->home) {
        option(list,"search","Buscar na página","Ctrl+F",[this]{
            dismiss();
            gtk_widget_show(findBox);
            gtk_widget_grab_focus(findEntry);
            searchPage();
        });
        auto *row = box(false,5);
        pack(row,label("Zoom",nullptr,0),true);
        pack(row,tool("minus","Diminuir",[this]{zoom(-.1);menu();}));
        int percent = static_cast<int>(webkit_web_view_get_zoom_level(current->view)*100+.5);
        pack(row,button(label(std::to_string(percent)+"%"),"Restaurar zoom",[this]{zoom(0);menu();}));
        pack(row,tool("plus","Aumentar",[this]{zoom(.1);menu();}));
        pack(list,row);
    }
    option(list,"fullscreen",fullscreen ? "Sair da tela cheia" : "Tela cheia","F11",[this]{dismiss();fullScreen();});
    option(list,"sliders","Personalizar","",[this]{customize(menuBtn);});
    option(list,"close","Fechar aba","Ctrl+W",[this]{dismiss();close(current);});
    gtk_widget_show_all(pop);
}

void Browser::customize(Widget anchor) {
    auto *list = panel(anchor,"Personalizar");
    if (incognito) {
        pack(list,detail("As preferências são alteradas em uma janela normal."));
    } else {
        pack(list,label("Busca padrão","subhead",0));
        for (int i=0; i<3; ++i) {
            auto *item = option(list,engines[i].icon,engines[i].name,library.engine == i ? "Atual" : "",
                [this,i]{library.engine=i;library.save();dismiss();syncLibrary();});
            css(item,"chosen",library.engine == i);
        }
        pack(list,line());
        pack(list,label("Nova aba","subhead",0));
        auto toggle = [this,list](const string &name,bool *value) {
            auto *row = box(false,16,"pref-row");
            pack(row,label(name,nullptr,0),true);
            auto *control = gtk_switch_new();
            gtk_switch_set_active(GTK_SWITCH(control),*value);
            tip(control,name);
            g_object_set_data(G_OBJECT(control),"setting",value);
            g_signal_connect(control,"notify::active",G_CALLBACK(+[](GtkSwitch *sw,GParamSpec*,gpointer p) {
                auto *b = static_cast<Browser*>(p);
                auto *setting = static_cast<bool*>(g_object_get_data(G_OBJECT(sw),"setting"));
                *setting = gtk_switch_get_active(sw);
                b->library.save();
                b->syncLibrary();
            }),this);
            pack(row,control);
            pack(list,row);
        };
        toggle("Mostrar relógio",&library.clock);
        toggle("Mostrar atalhos",&library.showLinks);
        toggle("Escurecer paisagem",&library.twilight);
        pack(list,line());
        pack(list,detail("Clique com o botão direito em um atalho para editar ou remover."));
    }
    gtk_widget_show_all(pop);
}

void Browser::mark() {
    if (current->home || current->failed || !webAddress(current->uri)) return;
    if (incognito) { message("Abra uma janela normal para editar favoritos."); return; }
    auto &items = library.favorites;
    bool saved = library.favorite(current->uri);
    if (saved) {
        items.erase(std::remove_if(items.begin(),items.end(),[this](const Link &l){return l.uri==current->uri;}),items.end());
    } else items.insert(items.begin(),{current->title,current->uri});
    if (library.save()) message(saved ? "Favorito removido" : "Página salva nos favoritos");
    else message("Não foi possível gravar os favoritos.");
    refresh();
}

void Browser::links(bool bookmarks) {
    Widget list = panel(bookmarks ? favoriteBtn : menuBtn, bookmarks ? "Favoritos" : "Histórico");
    auto &items = bookmarks ? library.favorites : library.history;
    if (incognito && !bookmarks) pack(list,detail("Esta janela não salva seu histórico."));
    else if (items.empty()) pack(list,detail(bookmarks ? "Use a estrela da barra de endereços para salvar páginas." : "As páginas que você visitar aparecerão aqui."));
    else {
        if (!bookmarks) {
            option(list,"close","Limpar histórico","",[this]{
                auto *confirm = panel(menuBtn,"Limpar histórico?");
                pack(confirm,detail("Os endereços visitados serão removidos da lista neste dispositivo."));
                pack(confirm,button(label("Limpar histórico"),"",[this]{
                    library.history.clear(); closed.clear(); library.save(); dismiss();
                },"primary"));
                gtk_widget_show_all(pop);
            });
            pack(list,line());
        }
        for (const auto &link: items) {
            auto *text = box(true,3);
            auto *caption = label(link.name,nullptr,0);
            auto *url = label(hostOf(link.uri),"muted",0);
            for (auto *part:{caption,url}) {
                gtk_label_set_ellipsize(GTK_LABEL(part),PANGO_ELLIPSIZE_END);
                gtk_label_set_max_width_chars(GTK_LABEL(part),26);
                pack(text,part);
            }
            auto *row = box();
            pack(row,button(text,link.uri,[this,link]{open(link.uri);},"row"),true);
            if (bookmarks && !incognito) {
                pack(row,tool("close","Remover favorito",[this,link]{
                    auto &favs = library.favorites;
                    favs.erase(std::remove_if(favs.begin(),favs.end(),[&](const Link &l){
                        return l.uri == link.uri;
                    }),favs.end());
                    library.save();
                    refresh();
                    links(true);
                },14));
            }
            pack(list,row);
        }
    }
    gtk_widget_show_all(pop);
}

void Browser::siteDetails() {
    auto *area = panel(site,"Privacidade e conexão");
    auto *manager = webkit_web_context_get_website_data_manager(context);
    if (!current->home) {
        pack(area,detail(hostOf(current->uri)));
        GTlsCertificateFlags errors{};
        GTlsCertificate *certificate = nullptr;
        bool secure = !webkit_web_view_is_loading(current->view) && !current->failed &&
            webkit_web_view_get_tls_info(current->view,&certificate,&errors) && !errors;
        pack(area,label(secure ? "Conexão HTTPS" : "HTTPS não confirmado","subhead",0));
        pack(area,line());
    }
    pack(area,detail(webkit_website_data_manager_get_itp_enabled(manager) ?
        "A prevenção de rastreamento do WebKit está ativa." : "A prevenção de rastreamento está desativada."));
    if (incognito) pack(area,detail("O histórico desta janela não é gravado. Arquivos baixados ficam no dispositivo."));
    else option(area,"private","Abrir janela privada","",[this]{dismiss();spawn(app,true);});
    gtk_widget_show_all(pop);
}

void Browser::downloads() {
    auto *area = panel(downloadsBtn,"Downloads");
    if (transfers.empty()) pack(area,detail("Os downloads desta janela aparecerão aqui."));
    for (const auto &file : transfers) {
        pack(area,detail(file->name));
        auto *status = detail(file->status);
        g_weak_ref_set(&file->indicator,status);
        pack(area,status);
        pack(area,line());
    }
    gtk_widget_show_all(pop);
}

void Transfer::update(const string &text) {
    status = text;
    if (auto *w = g_weak_ref_get(&indicator)) {
        setText(GTK_WIDGET(w),status);
        g_object_unref(w);
    }
}

void Browser::finishDownload(std::shared_ptr<Transfer> item) {
    if (item->failed) return;
    auto file = std::move(item->file);
    if (!file) return;
    item->update("Verificando com o Seven Guard…");
    auto *application = g_application_get_default();
    g_application_hold(application);
    file->scan([item,file,application](Download::Result result) {
        auto *w = g_weak_ref_get(&item->parent);
        auto owner = [w] {
            return w ? static_cast<Browser*>(g_object_get_data(G_OBJECT(w),"browser")) : nullptr;
        };
        if (result == Download::Result::Blocked) {
            item->update("Download bloqueado pelo Seven Guard.");
        } else if (result == Download::Result::Removed) {
            item->update("Arquivo removido durante o download. Confira a quarentena do Seven Guard.");
        } else {
            bool save = result != Download::Result::Unverified;
            if (!save && owner()) {
                auto *dialog = gtk_message_dialog_new(GTK_WINDOW(w),GTK_DIALOG_MODAL,GTK_MESSAGE_WARNING,
                    GTK_BUTTONS_NONE,"Verificação inconclusiva");
                gtk_message_dialog_format_secondary_text(GTK_MESSAGE_DIALOG(dialog),
                    "O Seven Guard não conseguiu verificar “%s”. Salve somente se confiar na origem.",item->name.c_str());
                gtk_dialog_add_buttons(GTK_DIALOG(dialog),"Cancelar",GTK_RESPONSE_CANCEL,
                    "Salvar mesmo assim",GTK_RESPONSE_ACCEPT,nullptr);
                gtk_dialog_set_default_response(GTK_DIALOG(dialog),GTK_RESPONSE_CANCEL);
                save = gtk_dialog_run(GTK_DIALOG(dialog)) == GTK_RESPONSE_ACCEPT;
                gtk_widget_destroy(dialog);
            }
            if (!save) item->update("Download cancelado. A verificação foi inconclusiva.");
            else if (!file->publish()) item->update("Não foi possível salvar o download.");
            else if (result == Download::Result::Unverified) item->update("Salvo sem verificação.");
            else item->update("Download concluído.");
        }
        if (owner()) owner()->message(item->status);
        if (w) g_object_unref(w);
        g_application_release(application);
    });
}

void Browser::watchDownloads() {
    g_signal_connect(context,"download-started",G_CALLBACK(+[](WebKitWebContext*, WebKitDownload *d,gpointer p) {
        auto *b = static_cast<Browser*>(p);
        auto *v = webkit_download_get_web_view(d);
        auto *window = v ? gtk_widget_get_toplevel(GTK_WIDGET(v)) : nullptr;
        if (!window || !g_object_get_data(G_OBJECT(window),"browser")) {
            webkit_download_cancel(d);
            return;
        }
        if (window != b->window) return;
        // Keep the handler even if the window closes before the request returns.
        // Otherwise WebKit can fall back to writing to Downloads directly.
        g_signal_connect_data(d,"decide-destination",G_CALLBACK(+[](WebKitDownload *download,const char *name,gpointer parent)->gboolean {
            auto *owner = static_cast<Browser*>(g_object_get_data(G_OBJECT(parent),"browser"));
            if (!owner) { webkit_download_cancel(download); return TRUE; }
            auto *dialog = gtk_file_chooser_native_new("Salvar arquivo",GTK_WINDOW(parent),GTK_FILE_CHOOSER_ACTION_SAVE,"Salvar","Cancelar");
            auto *chooser = GTK_FILE_CHOOSER(dialog);
            gchar *base = g_path_get_basename(name && *name ? name : "download");
            gtk_file_chooser_set_current_name(chooser,base);
            g_free(base);
            auto *folder = g_get_user_special_dir(G_USER_DIRECTORY_DOWNLOAD);
            if (folder && g_file_test(folder,G_FILE_TEST_IS_DIR)) gtk_file_chooser_set_current_folder(chooser,folder);
            gtk_file_chooser_set_do_overwrite_confirmation(chooser,TRUE);
            int response = gtk_native_dialog_run(GTK_NATIVE_DIALOG(dialog));
            gchar *destination = response == GTK_RESPONSE_ACCEPT ? gtk_file_chooser_get_filename(chooser) : nullptr;
            g_object_unref(dialog);
            if (!destination || !g_object_get_data(G_OBJECT(parent),"browser")) {
                g_free(destination);
                webkit_download_cancel(download);
                return TRUE;
            }
            auto transfer = std::make_shared<Transfer>(GTK_WIDGET(parent));
            transfer->file = std::make_shared<Download>();
            gchar *displayName = g_filename_display_basename(destination);
            transfer->name = displayName;
            g_free(displayName);
            gchar *uri = transfer->file->prepare(destination)
                ? g_filename_to_uri(transfer->file->path().c_str(),nullptr,nullptr) : nullptr;
            g_free(destination);
            if (!uri) {
                owner->message("Não foi possível preparar o download nessa pasta.");
                webkit_download_cancel(download);
                return TRUE;
            }
            transfer->status = "Em andamento";
            owner->transfers.insert(owner->transfers.begin(),transfer);
            auto *hold = new std::shared_ptr<Transfer>(transfer);
            g_object_set_data_full(G_OBJECT(download),"transfer",hold,+[](gpointer h){delete static_cast<std::shared_ptr<Transfer>*>(h);});
            g_signal_connect(download,"failed",G_CALLBACK(+[](WebKitDownload*,GError*,gpointer f){
                auto *item = static_cast<Transfer*>(f);
                item->failed = true;
                item->file.reset();
                item->update("Interrompido");
            }),transfer.get());
            g_signal_connect(download,"finished",G_CALLBACK(+[](WebKitDownload*,gpointer f){
                Browser::finishDownload(*static_cast<std::shared_ptr<Transfer>*>(f));
            }),hold);
            webkit_download_set_allow_overwrite(download,TRUE);
            webkit_download_set_destination(download,uri);
            g_free(uri);
            owner->message("Download iniciado");
            return TRUE;
        }),g_object_ref(window),+[](gpointer w,GClosure*) { g_object_unref(w); },GConnectFlags(0));
    }),this);
}

bool Browser::applyGuard(const GuardRules &rules) {
    if (incognito) return false;
    auto previous = library.guard;
    library.guard = rules;
    if (!library.save()) {
        library.guard = previous;
        message("Seven Guard não conseguiu salvar as regras. As anteriores continuam valendo.");
        return false;
    }
    // Normal windows share a context. Private windows each have their own.
    std::set<WebKitWebContext *> notified;
    for (auto *it = gtk_application_get_windows(app); it; it = it->next) {
        auto *browser = static_cast<Browser*>(g_object_get_data(G_OBJECT(it->data),"browser"));
        if (!browser || !notified.insert(browser->context).second) continue;
        auto *msg = webkit_user_message_new("seven-guard-rules",rules.serialize());
        webkit_web_context_send_message_to_all_extensions(browser->context,msg);
    }
    return true;
}

void Browser::guardPanel() {
    auto *list = panel(guardBtn,"Seven Guard");
    gtk_widget_set_size_request(list,324,-1);
    auto *summary = box(false,12,"guard-summary");
    pack(summary,icon("shield",32,"#7cebdd"));
    auto *details = box(true,3);
    const auto count = current->blocked;
    auto number = count >= 100 ? string("99+") : std::to_string(count);
    pack(details,label(number + (count == 1 ? " bloqueio nesta aba" : " bloqueios nesta aba"),"guard-title",0));
    const char *status = !g_file_test(SEVEN_GUARD_DIR "/seven-guard.so",G_FILE_TEST_IS_REGULAR) ?
        "Módulo de filtragem ausente" :
        current->home || current->guardDenied ? "Regras locais do navegador" :
        current->guardReady ? "Filtro do WebKit conectado" : "Filtro do WebKit não confirmado";
    pack(details,label(status,"muted",0));
    if (count) pack(details,label(std::to_string(current->trackersBlocked) + " rastreadores  ·  " +
        std::to_string(current->customBlocked) + " regras  ·  " + std::to_string(current->httpBlocked) + " HTTP", "muted",0));
    pack(summary,details,true);
    pack(list,summary);
    auto toggle = [this,list](const string &name,const string &caption,int which) {
        auto *row = box(false,10,"pref-row");
        auto *words = box(true,2);
        pack(words,label(name,nullptr,0));
        pack(words,label(caption,"muted",0));
        pack(row,words,true);
        auto *sw = gtk_switch_new();
        gtk_widget_set_valign(sw,GTK_ALIGN_CENTER);
        gtk_switch_set_active(GTK_SWITCH(sw),which == 0 ? library.guard.trackers : which == 1 ? library.guard.httpsOnly : library.guard.privacySignal);
        gtk_widget_set_sensitive(sw,!incognito);
        tip(sw,name);
        g_object_set_data(G_OBJECT(sw),"guard-setting",GINT_TO_POINTER(which));
        g_signal_connect(sw,"notify::active",G_CALLBACK(+[](GtkSwitch *sw,GParamSpec*,gpointer data) {
            auto *b = static_cast<Browser*>(data);
            auto rules = b->library.guard;
            const int which = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(sw),"guard-setting"));
            auto &setting = which == 0 ? rules.trackers : which == 1 ? rules.httpsOnly : rules.privacySignal;
            const bool enabled = gtk_switch_get_active(sw);
            if (setting == enabled) return;
            setting = enabled;
            if (!b->applyGuard(rules)) gtk_switch_set_active(sw,!enabled);
        }),this);
        pack(row,sw);
        pack(list,row);
    };
    toggle("Bloquear rastreadores",std::to_string(GuardRules::trackerCount()) + " domínios conhecidos e subdomínios",0);
    toggle("Somente HTTPS","Bloqueia HTTP, inclusive na rede local",1);
    toggle("Global Privacy Control","Solicita que sites não vendam seus dados",2);
    pack(list,line());
    auto domainList = [this,list](bool exception) -> Widget {
        pack(list,label(exception ? "Exceções de rastreamento" : "Domínios bloqueados","subhead",0));
        if (exception) pack(list,detail("A exceção vale só para o endereço exato da lista de rastreadores. Bloqueios manuais e Somente HTTPS continuam valendo."));
        Widget entry = nullptr;
        if (!incognito) {
            auto *form = box(false,6,"guard-form");
            entry = gtk_entry_new();
            gtk_entry_set_width_chars(GTK_ENTRY(entry),14);
            gtk_entry_set_placeholder_text(GTK_ENTRY(entry),exception ? "cdn.exemplo.com" : "exemplo.com");
            gtk_entry_set_max_length(GTK_ENTRY(entry),1024);
            tip(entry,"Domínio ou IP, sem protocolo, porta ou caminho");
            pack(form,entry,true);
            auto add = [this,entry,exception] {
                auto host = GuardRules::normalize(trim(entryText(entry)));
                auto rules = library.guard;
                auto &items = exception ? rules.trackerExceptions : rules.domains;
                if (host.empty()) {
                    css(entry,"invalid");
                    message("Digite apenas o domínio ou IP, sem protocolo, porta ou caminho.");
                } else if (items.count(host)) {
                    message("Este domínio já está na lista.");
                } else if (items.size() >= GuardRules::maxDomains) {
                    message("A lista está cheia. Remova um domínio para adicionar outro.");
                } else if (exception && GuardRules{}.check("https://" + host) != GuardBlock::Tracker) {
                    message("Este endereço não está na lista de rastreadores.");
                } else {
                    items.insert(host);
                    if (applyGuard(rules)) {
                        guardPanel();
                        message(exception ? "Exceção adicionada." : "Domínio bloqueado nas próximas solicitações.");
                    }
                }
            };
            event(entry,[entry]{css(entry,"invalid",false);},"changed");
            event(entry,add,"activate");
            pack(form,button(label(exception ? "Permitir" : "Bloquear"),
                exception ? "Permitir rastreador exato" : "Bloquear domínio",add,"primary"));
            pack(list,form);
        }
        const auto &items = exception ? library.guard.trackerExceptions : library.guard.domains;
        for (const auto &host : items) {
            auto *row = box(false,6,"guard-domain");
            auto *text = label(host,nullptr,0);
            tip(text,host);
            gtk_label_set_ellipsize(GTK_LABEL(text),PANGO_ELLIPSIZE_MIDDLE);
            gtk_label_set_max_width_chars(GTK_LABEL(text),26);
            pack(row,text,true);
            if (!incognito) pack(row,tool("close","Remover " + host,[this,host,exception] {
                auto rules = library.guard;
                (exception ? rules.trackerExceptions : rules.domains).erase(host);
                if (applyGuard(rules)) guardPanel();
            },15));
            pack(list,row);
        }
        if (incognito && items.empty()) pack(list,detail("Nenhum domínio adicionado."));
        return entry;
    };
    Widget entry = domainList(false);
    pack(list,detail(incognito ? "As mesmas regras valem aqui. Edite a lista em uma janela normal." :
        "Inclui subdomínios e janelas privadas. Recarregue a página para testar as mudanças."));
    pack(list,line());
    domainList(true);
    gtk_widget_show_all(pop);
    if (entry) gtk_widget_grab_focus(entry);
}
