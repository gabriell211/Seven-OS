#include "widgets.hpp"
#include <librsvg/rsvg.h>
#include <unordered_map>
#include <utility>

string assets(const char *filename) { return string(SEVEN_DATA_DIR) + "/" + filename; }
void loadStyle() {
    auto *css = gtk_css_provider_new();
    GError *error = nullptr;
    if (!gtk_css_provider_load_from_path(css, assets("style.css").c_str(), &error))
        g_error("Seven Browser CSS: %s", error->message);
    gtk_style_context_add_provider_for_screen(gdk_screen_get_default(),
        GTK_STYLE_PROVIDER(css), GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    g_object_unref(css);
}

void css(Widget w, const char *name, bool active) {
    if (!name) return;
    auto *context = gtk_widget_get_style_context(w);
    if (active) gtk_style_context_add_class(context, name);
    else gtk_style_context_remove_class(context, name);
}
Widget box(bool vertical, int gap, const char *style) {
    Widget w = gtk_box_new(vertical ? GTK_ORIENTATION_VERTICAL : GTK_ORIENTATION_HORIZONTAL, gap);
    css(w, style);
    return w;
}
void pack(Widget parent, Widget child, bool expand) {
    gtk_box_pack_start(GTK_BOX(parent), child, expand, true, 0);
}
Widget label(const string &text, const char *style, float align) {
    auto *w = gtk_label_new(text.c_str());
    gtk_label_set_xalign(GTK_LABEL(w), align);
    css(w, style);
    return w;
}
void tip(Widget w, const string &text) {
    gtk_widget_set_tooltip_text(w, text.c_str());
    atk_object_set_name(gtk_widget_get_accessible(w), text.c_str());
}
void event(Widget w, Action fn, const char *signal) {
    g_signal_connect_data(w, signal, G_CALLBACK(+[](Widget, gpointer data){
        // The action can destroy its own source button.
        auto f = *static_cast<Action *>(data);
        f();
    }), new Action(std::move(fn)), +[](gpointer data, GClosure*) {
        delete static_cast<Action *>(data);
    }, GConnectFlags(0));
}
Widget button(Widget child, const string &tooltip, Action fn, const char *style) {
    auto *w = gtk_button_new();
    css(w, style);
    if (child) gtk_container_add(GTK_CONTAINER(w), child);
    gtk_widget_set_focus_on_click(w, FALSE);
    if (!tooltip.empty()) tip(w, tooltip);
    event(w, std::move(fn));
    return w;
}
Widget tool(const string &glyph, const string &text, Action fn, int size) {
    return button(icon(glyph, size), text, std::move(fn));
}
void replace(Widget bin, Widget child) {
    Widget old = gtk_bin_get_child(GTK_BIN(bin));
    if (old) gtk_widget_destroy(old);
    gtk_container_add(GTK_CONTAINER(bin), child);
    gtk_widget_show_all(child);
}
void clearBox(Widget parent) {
    auto *children = gtk_container_get_children(GTK_CONTAINER(parent));
    for (GList *l = children; l; l = l->next) gtk_widget_destroy(GTK_WIDGET(l->data));
    g_list_free(children);
}
Widget line() { return gtk_separator_new(GTK_ORIENTATION_HORIZONTAL); }
string entryText(Widget w) { return gtk_entry_get_text(GTK_ENTRY(w)); }
void setText(Widget w, const string &value) { gtk_label_set_text(GTK_LABEL(w),value.c_str()); }
void show(Widget w, bool visible) { gtk_widget_set_visible(w, visible); }

static const std::unordered_map<string, string> paths = {
    {"left","M20 12H4m7-7-7 7 7 7"}, {"right","M4 12h16m-7-7 7 7-7 7"},
    {"up","M6 15l6-6 6 6"}, {"down","M6 9l6 6 6-6"},
    {"close","M6 6l12 12M18 6 6 18"}, {"plus","M5 12h14M12 5v14"}, {"minus","M5 12h14"},
    {"reload","M20 5v5h-5M20 10a8.2 8.2 0 1 0-.6 6"},
    {"home","M3 10l9-7 9 7v10H15v-7H9v7H3Z"},
    {"search","M17.5 10.5a7 7 0 1 1-14 0 7 7 0 1 1 14 0M16 16l5 5"},
    {"shield","M12 2 20 5V11Q20 18 12 22Q4 18 4 11V5ZM8.5 11.5l2.2 2.2 4.6-4.6"},
    {"lock","M6 10h12a1 1 0 0 1 1 1v9H5v-9a1 1 0 0 1 1-1M8 10V7a4 4 0 0 1 8 0v3M12 14v2"},
    {"info","M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v5M12 8v.2"},
    {"star","M12 2.5l3 6.1 6.8 1-4.9 4.8 1.2 6.7-6.1-3.2-6.1 3.2 1.2-6.7-4.9-4.8 6.8-1Z"},
    {"bookmark","M6 3h12v18l-6-4-6 4Z"},
    {"history","M3 5v5H8M3.5 10a8.8 8.8 0 1 1 1.8 7.4M12 7v5l3 2"},
    {"download","M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"},
    {"menu","M4 6h16M4 12h16M4 18h16"},
    {"edit","M4 16 16 4a2.8 2.8 0 0 1 4 4L8 20l-5 1Z M14 6l4 4"},
    {"sliders","M3 6h3m4 0h11M3 12h11m4 0h3M3 18h5m4 0h9M10 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M12 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0"},
    {"check","M4 12l5 5L20 6"}, {"tabs","M4 5h16v14H4ZM4 9h16M10 5v4"},
    {"fullscreen","M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6"},
    {"private","M3 12h18M6 12l2-8h8l2 8M10 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0M20 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0M10 17q2-2 4 0"},
    {"globe","M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 1 1 19 0M3 12h18M12 2.5q-8 9.5 0 19 8-9.5 0-19Z"},
    {"mountain","M2 19 9 6l5 9 3-5 5 9ZM7 10l2 1 2-1M19 5a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0"},
    {"window","M3 4h18v16H3ZM3 9h18"}
};

static const std::unordered_map<string, string> marks = {
    {"google", R"(<path fill="#4285F4" d="M22.6 12.3q0-1.2-.2-2H12v4.1h6a5 5 0 0 1-2.2 3.3v2.8h3.5c2.1-2 3.3-4.8 3.3-8.2"/><path fill="#34A853" d="M12 23a10.4 10.4 0 0 0 7.3-2.5l-3.5-2.8a6.4 6.4 0 0 1-10-3.4H2.2v2.9A11 11 0 0 0 12 23"/><path fill="#FBBC05" d="M5.8 14.3a6.9 6.9 0 0 1 0-4.6V6.8H2.2a11.1 11.1 0 0 0 0 10.4Z"/><path fill="#EA4335" d="M5.8 9.7a6.6 6.6 0 0 1 10.7-2.6l3.2-3.2a11 11 0 0 0-17.5 2.9Z"/>)"},
    {"youtube", R"(<rect x="0" y="3.8" width="24" height="16.4" rx="4.8" fill="#fb142d"/><path fill="white" d="M10 8v8l6.4-4Z"/>)"},
    {"gmail", R"(<path fill="#4285f4" d="M0 6v13q0 2 2 2h3V9Z"/><path fill="#34a853" d="M24 6v13q0 2-2 2h-3V9Z"/><path fill="#ea4335" d="M0 7l12 9L24 7V6q0-4-4-2l-8 6-8-6Q0 2 0 6Z"/><path fill="#b72b22" d="M0 8V6q0-5 5-1.4v7Z"/><path fill="#fbbc05" d="M24 8V6q0-5-5-1.4v7Z"/>)"},
    {"github", R"(<path fill="#141924" d="M12 1a11 11 0 0 0-3.5 21.45c.55.1.75-.24.75-.53v-2.1c-3 .65-3.7-1.3-3.7-1.3-.48-1.3-1.2-1.6-1.2-1.6-1-.68.08-.68.08-.68 1.1.08 1.7 1.18 1.7 1.18 1 1.66 2.57 1.2 3.18.92.1-.7.4-1.2.7-1.5-2.5-.28-5-1.21-5-5.44 0-1.2.4-2.2 1.13-2.95-.12-.28-.5-1.4.1-2.92 0 0 .93-.29 3.03 1.14a10.3 10.3 0 0 1 5.53 0c2.1-1.43 3.03-1.14 3.03-1.14.6 1.52.22 2.64.1 2.92A4.25 4.25 0 0 1 19 11.4c0 4.23-2.55 5.16-5 5.44.4.35.74 1 .74 2.04v3.04c0 .3.2.64.76.53A11 11 0 0 0 12 1Z"/>)"},
    {"maps", R"(<path fill="#34a853" d="M12 23C10 17 3.8 14 3.8 9a8.2 8.2 0 1 1 16.4 0C20.2 14 14 17 12 23Z"/><path fill="#4285f4" d="M5 4l8 7-6 5Q1.5 9 5 4"/><path fill="#ea4335" d="M5 4q4-5 12-2l-7 7Z"/><path fill="#fbbc04" d="M4 11 14 1l4 2L6 15Z"/><circle cx="12" cy="9" r="3.3" fill="white"/>)"},
    {"wiki", R"(<path fill="#10141e" d="M0 5h6v1H4l5 11 2-4-3-7H7V5h9v1h-1l-2.3 4.8 2.8 6L20 6h-2V5h6v1h-2l-6.2 14h-1L12 14l-3 6H8L1.8 6H0ZM10 6l2 4 1.8-4Z"/>)"},
    {"duck", R"(<circle cx="12" cy="12" r="11" fill="#ed6037"/><path d="M9 20V12a4.5 4.5 0 1 1 6-2l-2 2L15 20Z" fill="white"/><path fill="#ffc428" d="M11 10l8-1q0 4-8 3Z"/><circle cx="10" cy="8" r="1" fill="#212431"/>)"},
    {"bing", R"(<path fill="#078fbb" d="M5 1l5 2v13l6-3-4-5 7 3q4 4-1 7l-8 5-5-3Z"/>)"}
};

Widget icon(const string &name, int size, const char *color) {
    GdkPixbuf *pixels = nullptr;
    RsvgHandle *svg = nullptr;
    if (name == "seven")
        svg = rsvg_handle_new_from_file(SEVEN_ICON, nullptr);
    if (!svg) {
        string body;
        auto mark = marks.find(name);
        if (mark != marks.end()) body = mark->second;
        else {
            auto glyph = paths.find(name == "saved" ? "star" : name);
            auto &path = glyph == paths.end() ? paths.at("globe") : glyph->second;
            body = "<path fill='" + string(name == "saved" ? color : "none") + "' stroke='" + color +
                "' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' d='" + path + "'/>";
        }
        string xml = "<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48' viewBox='0 0 24 24'>" + body + "</svg>";
        svg = rsvg_handle_new_from_data(reinterpret_cast<const guint8 *>(xml.data()), xml.size(), nullptr);
    }
    if (svg) {
        auto *surface = cairo_image_surface_create(CAIRO_FORMAT_ARGB32,size,size);
        auto *cr = cairo_create(surface);
        RsvgRectangle rect{0.0,0.0,static_cast<double>(size),static_cast<double>(size)};
        if (rsvg_handle_render_document(svg,cr,&rect,nullptr))
            pixels = gdk_pixbuf_get_from_surface(surface,0,0,size,size);
        cairo_destroy(cr);
        cairo_surface_destroy(surface);
        g_object_unref(svg);
    }
    Widget image = gtk_image_new_from_pixbuf(pixels);
    if (pixels) g_object_unref(pixels);
    return image;
}
