// SPDX-License-Identifier: MIT
#include <gtk/gtk.h>

static gboolean press(GtkWidget *widget, GdkEventKey *event, gpointer data)
{
    GtkClipboard *clip = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    if (event->keyval == GDK_KEY_c) {
        // Exercise GTK's actual SAVE_TARGETS behaviour on Wayland.
        gtk_clipboard_set_text(clip, "Seleção do GTK 3", -1);
    } else if (event->keyval == GDK_KEY_v) {
        gchar *msg = gtk_clipboard_wait_for_text(clip);
        g_print("GTK paste %s\n", msg ? msg : "(null)");
        g_free(msg);
    }
    return TRUE;
}

int main(int argc, char **argv)
{
    gtk_init(&argc, &argv);
    GtkWidget *window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_default_size(GTK_WINDOW(window), 600, 400);
    gtk_window_set_title(GTK_WINDOW(window), "Seven — GTK clipboard test");
    gtk_window_set_decorated(GTK_WINDOW(window), FALSE);
    g_signal_connect(window, "key-press-event", G_CALLBACK(press), NULL);
    g_signal_connect(window, "destroy", G_CALLBACK(gtk_main_quit), NULL);
    gtk_widget_show_all(window);
    gtk_main();
    return 0;
}
