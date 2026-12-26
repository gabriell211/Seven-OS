#include "browser.hpp"
#include <sys/stat.h>
#include <cstring>

static int command(GtkApplication *app, GApplicationCommandLine *line, gpointer) {
    int count = 0;
    gchar **args = g_application_command_line_get_arguments(line, &count);
    bool newWindow = false, priv = false, valid = true;
    std::vector<string> urls;
    for (int i = 1; i < count; ++i) {
        string value = args[i];
        if (value == "--new-window") newWindow = true;
        else if (value == "--private") priv = true;
        else if (webAddress(value)) urls.push_back(value);
        else valid = false;
    }
    g_strfreev(args);
    if (!valid) {
        g_application_command_line_printerr(line,"Uso: seven-browser [--new-window] [--private] [https://site]\n");
        return 2;
    }
    Browser *target = nullptr;
    if (!newWindow && !priv) {
        for (auto *l = gtk_application_get_windows(app); l; l = l->next) {
            auto *existing = static_cast<Browser *>(g_object_get_data(G_OBJECT(l->data),"browser"));
            if (existing && !existing->incognito) { target = existing; break; }
        }
    }
    if (!target) target = new Browser(app,priv);
    if (urls.empty()) target->add();
    for (const auto &url: urls) target->add(url);
    target->present();
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && std::strcmp(argv[1],"--version") == 0) {
        g_print("Seven Browser 0.1.0 · WebKitGTK %u.%u.%u\n",webkit_get_major_version(),
            webkit_get_minor_version(),webkit_get_micro_version());
        return 0;
    }
    umask(0077);
    g_set_prgname("seven-browser");
    g_set_application_name("Seven Browser");
    auto *app = gtk_application_new("os.seven.Browser", G_APPLICATION_HANDLES_COMMAND_LINE);
    g_signal_connect(app, "startup", G_CALLBACK(+[](GtkApplication*, gpointer) {
        g_object_set(gtk_settings_get_default(), "gtk-application-prefer-dark-theme", TRUE, nullptr);
        loadStyle();
    }), nullptr);
    g_signal_connect(app, "command-line", G_CALLBACK(command), nullptr);
    int status = g_application_run(G_APPLICATION(app), argc, argv);
    g_object_unref(app);
    return status;
}
