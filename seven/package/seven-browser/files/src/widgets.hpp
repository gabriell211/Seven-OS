#pragma once
#include <gtk/gtk.h>
#include <functional>
#include <string>

using std::string;
using Action = std::function<void()>;
using Widget = GtkWidget*;
void css(Widget w, const char *name, bool active = true);
Widget box(bool vertical = false, int gap = 0, const char *style = nullptr);
void pack(Widget parent, Widget child, bool expand = false);
Widget label(const string &text, const char *style = nullptr, float align = 0.5);
void tip(Widget w, const string &text);
void event(Widget w, Action fn, const char *signal = "clicked");
Widget icon(const string &name, int size = 18, const char *color = "#dae1f3");
Widget button(Widget child, const string &tooltip, Action fn, const char *style = "tool");
Widget tool(const string &glyph, const string &text, Action fn, int size = 18);
void replace(Widget bin, Widget child);
void clearBox(Widget parent);
Widget line();
string entryText(Widget w);
void setText(Widget w, const string &value);
void show(Widget w, bool visible);
string assets(const char *filename);
void loadStyle();
