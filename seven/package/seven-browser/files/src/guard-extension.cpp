#include "guard.hpp"
#include <webkit2/webkit-web-extension.h>

namespace {
GuardRules rules;

// WebKit emits this before sending the request and again for each redirect.
// This includes embedded images and scripts that skip UI navigation policies.
gboolean filter(WebKitWebPage *page, WebKitURIRequest *request, WebKitURIResponse *, gpointer) {
    const auto *uri = webkit_uri_request_get_uri(request);
    if (!uri) return FALSE;
    const auto reason = rules.check(uri);
    if (reason == GuardBlock::None) {
        // Never modify WebKit's other requests or attach identifiers.
        if (rules.privacySignal && (g_uri_peek_scheme(uri) &&
            (!g_ascii_strcasecmp(g_uri_peek_scheme(uri),"https") || !g_ascii_strcasecmp(g_uri_peek_scheme(uri),"http")))) {
            if (auto *headers = webkit_uri_request_get_http_headers(request))
                soup_message_headers_replace(headers,"Sec-GPC","1");
        }
        return FALSE;
    }
    // Send only a bounded count of events. No URL, payload or persistent log.
    unsigned count = GPOINTER_TO_UINT(g_object_get_data(G_OBJECT(page),"guard-count"));
    if (count >= 100) return TRUE;
    g_object_set_data(G_OBJECT(page),"guard-count",GUINT_TO_POINTER(count + 1));
    auto *msg = webkit_user_message_new("seven-guard-block",g_variant_new_uint32(static_cast<guint32>(reason)));
    webkit_web_page_send_message_to_view(page,msg,nullptr,nullptr,nullptr);
    return TRUE;
}

void attach(WebKitWebExtension *, WebKitWebPage *page, gpointer) {
    g_signal_connect(page,"send-request",G_CALLBACK(filter),nullptr);
    auto *msg = webkit_user_message_new("seven-guard-ready",nullptr);
    webkit_web_page_send_message_to_view(page,msg,nullptr,nullptr,nullptr);
}

void update(WebKitWebExtension *, WebKitUserMessage *message, gpointer) {
    if (!g_strcmp0(webkit_user_message_get_name(message),"seven-guard-rules"))
        rules.update(webkit_user_message_get_parameters(message));
}
}

extern "C" G_MODULE_EXPORT void webkit_web_extension_initialize_with_user_data(
        WebKitWebExtension *extension, const GVariant *data) {
    rules.update(const_cast<GVariant *>(data));
    g_signal_connect(extension,"page-created",G_CALLBACK(attach),nullptr);
    g_signal_connect(extension,"user-message-received",G_CALLBACK(update),nullptr);
}
