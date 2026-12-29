#include "Setup.hpp"
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QJsonDocument>

void Setup::request(const QString &method, const QVariantList &arguments)
{
    if (m_busy || m_welcome) return;
    if (method == "StartEncrypted" &&
        !m_bus.connectionCapabilities().testFlag(QDBusConnection::UnixFileDescriptorPassing)) {
        m_stage = "failed";
        issue("O serviço de instalação não permite o envio seguro da senha.");
        return;
    }
    m_busy = true;
    emit changed();
    const QString endpoint = "org.seven.Installer";
    auto message = QDBusMessage::createMethodCall(endpoint, "/org/seven/Installer", endpoint, method);
    message.setArguments(arguments);
    auto *watch = new QDBusPendingCallWatcher(m_bus.asyncCall(message, 30000), this);
    connect(watch, &QDBusPendingCallWatcher::finished, this, [this, method](QDBusPendingCallWatcher *call) {
        const QDBusPendingReply<QString> response = *call;
        call->deleteLater();
        m_busy = false;
        const auto payload = response.isError() ? QJsonDocument() : QJsonDocument::fromJson(response.value().toUtf8());
        if (!payload.isObject() || payload.object().isEmpty()) {
            issue("Não foi possível consultar o serviço de instalação.");
            return;
        }
        reply(method, payload.object());
    });
}
