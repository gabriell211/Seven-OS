#include "browser.hpp"
#include <algorithm>
#include <cmath>

static string markFor(const string &url) {
    string host = hostOf(url);
    if (host == "www.youtube.com" || host == "youtube.com") return "youtube";
    if (host == "github.com") return "github";
    if (host == "mail.google.com") return "gmail";
    if (host == "pt.wikipedia.org" || host == "www.wikipedia.org") return "wiki";
    if (host == "maps.google.com") return "maps";
    if (host == "google.com" || host == "www.google.com") return "google";
    return "globe";
}

void Browser::buildHome() {
    home = gtk_overlay_new();
    gtk_container_add(GTK_CONTAINER(pages),home);
    landscape = gdk_pixbuf_new_from_file(assets("horizonte.jpg").c_str(),nullptr);
    wallpaper = gtk_drawing_area_new();
    gtk_widget_set_can_focus(wallpaper,TRUE);
    gtk_container_add(GTK_CONTAINER(home),wallpaper);
    g_signal_connect(wallpaper,"draw",G_CALLBACK(+[](Widget w,cairo_t *cr,gpointer p)->gboolean {
        const Browser &b = *static_cast<Browser *>(p);
        double width = gtk_widget_get_allocated_width(w);
        double height = gtk_widget_get_allocated_height(w);
        if (b.landscape && width > 0 && height > 0) {
            double iw = gdk_pixbuf_get_width(b.landscape);
            double ih = gdk_pixbuf_get_height(b.landscape);
            double scale = std::max(width/iw,height/ih);
            cairo_save(cr);
            cairo_translate(cr,(width-iw*scale)*0.54,(height-ih*scale)*0.5);
            cairo_scale(cr,scale,scale);
            gdk_cairo_set_source_pixbuf(cr,b.landscape,0,0);
            cairo_paint(cr);
            cairo_restore(cr);
        }
        bool dark = b.library.twilight || b.incognito;
        auto *tint = cairo_pattern_create_linear(0,0,0,height);
        cairo_pattern_add_color_stop_rgba(tint,0,.03,.05,.16,dark ? .58 : .08);
        cairo_pattern_add_color_stop_rgba(tint,.48,.09,.09,.22,dark ? .50 : .02);
        cairo_pattern_add_color_stop_rgba(tint,.73,.05,.06,.18,dark ? .60 : .04);
        cairo_pattern_add_color_stop_rgba(tint,1,.015,.03,.12,dark ? .74 : .42);
        cairo_set_source(cr,tint);
        cairo_paint(cr);
        cairo_pattern_destroy(tint);
        return TRUE;
    }),this);
    auto *content = box(true,0,"landing");
    gtk_overlay_add_overlay(GTK_OVERLAY(home),content);
    gtk_widget_set_halign(content, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(content, GTK_ALIGN_CENTER);
    timeText = label("","clock");
    dateText = label("","date");
    pack(content,timeText);
    pack(content,dateText);
    auto *search = box(false,8,"home-search");
    gtk_widget_set_halign(search,GTK_ALIGN_CENTER);
    gtk_widget_set_size_request(search,610,-1);
    pack(content,search);
    provider = button(nullptr,"Mecanismo de busca",[this]{customize(provider);},"provider");
    pack(search,provider);
    homeEntry = gtk_entry_new();
    gtk_entry_set_width_chars(GTK_ENTRY(homeEntry),8);
    gtk_entry_set_max_length(GTK_ENTRY(homeEntry),8192);
    gtk_entry_set_placeholder_text(GTK_ENTRY(homeEntry),"Pesquise ou digite um endereço");
    atk_object_set_name(gtk_widget_get_accessible(homeEntry),"Pesquisar na web");
    event(homeEntry,[this]{open(entryText(homeEntry));},"activate");
    pack(search,homeEntry,true);
    auto *go = button(icon("right",19,"#ffffff"),"Ir",[this]{open(entryText(homeEntry));},"go");
    gtk_widget_set_valign(go, GTK_ALIGN_CENTER);
    pack(search,go);
    shortcuts = box(false,12,"shortcuts");
    gtk_widget_set_halign(shortcuts,GTK_ALIGN_CENTER);
    pack(content,shortcuts);
    auto *footer = box(false,10,"footer");
    gtk_widget_set_valign(footer,GTK_ALIGN_END);
    gtk_overlay_add_overlay(GTK_OVERLAY(home),footer);
    pack(footer,icon(incognito ? "private":"mountain",18,"#f3f4ff"));
    pack(footer,label(incognito ? "Navegação privada" : "Horizonte alpino","credit"));
    pack(footer,box(),true);
    auto *custom = box(false,7);
    pack(custom,icon("sliders",15,"#ffffff"));
    pack(custom,label("Personalizar"));
    Widget options = gtk_button_new();
    css(options,"custom");
    gtk_container_add(GTK_CONTAINER(options),custom);
    event(options,[this,options]{ customize(options); });
    pack(footer,options);
    g_signal_connect(wallpaper,"size-allocate",G_CALLBACK(+[](Widget, GtkAllocation *r,gpointer p){
        auto *b = static_cast<Browser*>(p);
        auto *field = gtk_widget_get_parent(b->homeEntry);
        int width = std::clamp(r->width-90,250,610);
        int before = 0;
        gtk_widget_get_size_request(field,&before,nullptr);
        if (before != width) {
            gtk_widget_set_size_request(field,width,-1);
            gtk_widget_add_tick_callback(field,+[](Widget widget,GdkFrameClock*,gpointer)->gboolean{
                gtk_widget_queue_resize(widget);
                return G_SOURCE_REMOVE;
            },nullptr,nullptr);
        }
        bool compact = r->height < 520 || r->width < 780;
        css(b->home,"compact",compact);
        gtk_box_set_spacing(GTK_BOX(b->shortcuts),r->width < 730 ? 2 : 12);
    }),this);
    updateTime();
    timer = g_timeout_add_seconds(10,+[](gpointer p)->gboolean{
        static_cast<Browser*>(p)->updateTime();
        return G_SOURCE_CONTINUE;
    },this);
}

void Browser::updateTime() {
    static const char *days[] = {"Segunda-feira","Terça-feira","Quarta-feira","Quinta-feira","Sexta-feira","Sábado","Domingo"};
    static const char *months[] = {"janeiro","fevereiro","março","abril","maio","junho","julho","agosto","setembro","outubro","novembro","dezembro"};
    auto *now = g_date_time_new_now_local();
    auto *time = g_date_time_format(now,"%H:%M");
    setText(timeText,time);
    setText(dateText,string(days[g_date_time_get_day_of_week(now)-1]) + ", " +
        std::to_string(g_date_time_get_day_of_month(now)) + " de " + months[g_date_time_get_month(now)-1]);
    g_free(time);
    g_date_time_unref(now);
}

void Browser::syncLibrary() {
    show(timeText,library.clock);
    show(dateText,library.clock);
    gtk_widget_queue_draw(wallpaper);
    auto *engine = box(false,5);
    pack(engine,icon(engines[library.engine].icon,22));
    pack(engine,icon("down",14,"#536177"));
    replace(provider,engine);
    tip(provider,engines[library.engine].name);
    clearBox(shortcuts);
    for (size_t i=0; i<=library.shortcuts.size(); ++i) {
        const bool create = i == library.shortcuts.size();
        if (create && (incognito || i >= 8)) break;
        Link link = create ? Link{"Adicionar",""} : library.shortcuts[i];
        auto *item = box(true,8);
        auto *plate = box(false,0,create ? "add-plate" : "plate");
        gtk_widget_set_halign(plate,GTK_ALIGN_CENTER);
        pack(plate,create ? icon("plus",23,"white") : icon(markFor(link.uri),26,"#243646"),true);
        pack(item,plate);
        Widget text = label(link.name,"shortcut-name");
        gtk_label_set_max_width_chars(GTK_LABEL(text),10);
        gtk_label_set_ellipsize(GTK_LABEL(text),PANGO_ELLIPSIZE_END);
        pack(item,text);
        auto *btn = button(item,create ? "Adicionar atalho" : link.uri,[this,link,create]{
            if (create) editLink(shortcuts,-1);
            else open(link.uri);
        },"shortcut");
        if (!create && !incognito) {
            g_object_set_data(G_OBJECT(btn),"index",GINT_TO_POINTER(static_cast<int>(i)));
            g_signal_connect(btn,"button-press-event",G_CALLBACK(+[](Widget widget, GdkEventButton *e,gpointer p)->gboolean {
                if (e->button != 3) return FALSE;
                auto *b = static_cast<Browser*>(p);
                b->editLink(b->shortcuts,GPOINTER_TO_INT(g_object_get_data(G_OBJECT(widget),"index")));
                return TRUE;
            }),this);
        }
        pack(shortcuts,btn);
    }
    gtk_widget_show_all(shortcuts);
    gtk_widget_queue_resize(home);
    show(shortcuts,library.showLinks);
}

void Browser::editLink(Widget anchor,int index) {
    if (incognito) return;
    const bool editing = index >= 0 && static_cast<size_t>(index)<library.shortcuts.size();
    auto *area = panel(anchor,editing ? "Editar atalho" : "Adicionar atalho");
    Widget name = gtk_entry_new();
    Widget uri = gtk_entry_new();
    gtk_entry_set_max_length(GTK_ENTRY(name),36);
    gtk_entry_set_placeholder_text(GTK_ENTRY(name),"Nome do atalho");
    gtk_entry_set_placeholder_text(GTK_ENTRY(uri),"Endereço do site");
    if (editing) {
        gtk_entry_set_text(GTK_ENTRY(name),library.shortcuts[index].name.c_str());
        gtk_entry_set_text(GTK_ENTRY(uri),library.shortcuts[index].uri.c_str());
    }
    pack(area,name);
    pack(area,uri);
    auto save = [this,editing,index,name,uri]{
        auto url = resolve(entryText(uri),library.engine,false);
        if (url.empty()) {
            gtk_widget_grab_focus(uri);
            css(uri,"invalid");
            return;
        }
        string title = trim(entryText(name));
        Link l{title.empty() ? hostOf(url) : title,url};
        if (editing && static_cast<size_t>(index) < library.shortcuts.size()) library.shortcuts[index] = l;
        else if (library.shortcuts.size() < 8) library.shortcuts.push_back(l);
        dismiss();
        if (!library.save()) message("Não foi possível salvar o atalho.");
        syncLibrary();
    };
    event(uri,save,"activate");
    auto *actions = box(false,6);
    if (editing) pack(actions,button(label("Remover"),"",[this,index]{
        if (static_cast<size_t>(index)<library.shortcuts.size()) library.shortcuts.erase(library.shortcuts.begin()+index);
        dismiss();
        library.save();
        syncLibrary();
    },"row"));
    pack(actions,button(label("Salvar"),"",save,"primary"),true);
    pack(area,actions);
    gtk_widget_show_all(pop);
    gtk_widget_grab_focus(name);
}
