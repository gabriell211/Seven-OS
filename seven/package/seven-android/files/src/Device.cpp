#include "Device.hpp"

#include <QElapsedTimer>
#include <QProcess>
#include <QRegularExpression>
#include <QThread>
#include <QUuid>

bool Device::validId(const QString &id)
{
    static const QRegularExpression pattern(R"(\A[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+\z)");
    return id.size() <= 255 && pattern.match(id).hasMatch();
}

QString Device::serial() const
{
    return QStringLiteral("127.0.0.1:") + QString::number(transport);
}

QStringList Device::arguments(const QString &socket, bool audio) const
{
    // All drives live in the user's private working directory. Never pass
    // arbitrary paths or user-supplied QEMU options to the device parser.
    QString path = socket;
    path.replace(",", ",,");
    QStringList args{
        "-nodefaults", "-no-user-config", "-no-reboot", "-machine", "q35,vmport=off",
        "-accel", accelerated ? "kvm" : "tcg", "-cpu", accelerated ? "host" : "max",
        // At full resolution the software compositor can starve Android's
        // system services during first boot. Keep a similar logical density.
        "-smp", accelerated ? "2" : "4", "-m", accelerated ? "3072" : "4096", "-display", "none",
        "-vnc", "unix:" + path + ",connections=1",
        "-sandbox", "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
        "-device", accelerated ? "virtio-vga,xres=720,yres=1280" : "virtio-vga,xres=480,yres=854",
        "-device", "virtio-keyboard-pci",
        "-device", "virtio-tablet-pci", "-device", "virtio-rng-pci",
        "-drive", "file=system.iso,format=raw,media=disk,readonly=on,if=virtio",
        "-drive", "file=data.img,format=raw,if=virtio",
        "-netdev", "user,id=net0,hostfwd=tcp:" + serial() + "-:5555",
        "-device", "virtio-net-pci,netdev=net0,romfile=",
        "-kernel", "kernel", "-initrd", "initrd.img", "-append",
        QStringLiteral("root=/dev/ram0 quiet SRC=/ DATA=/dev/vdb HWACCEL=0 DPI=")
            + (accelerated ? "320" : "213")
    };
    if (audio)
        args << "-audiodev" << "pipewire,id=sound" << "-device" << "intel-hda"
             << "-device" << "hda-output,audiodev=sound";
    return args;
}

QStringList Device::adbArguments(const QStringList &args) const
{
    return QStringList{"-P", QString::number(server), "-s", serial()} + args;
}

namespace {
struct Result {
    bool ok = false;
    QString text;
};

Result run(const QStringList &args, int timeout)
{
    QProcess command;
    command.setProcessChannelMode(QProcess::MergedChannels);
    command.start("/usr/bin/adb", args);
    if (!command.waitForStarted(3000)) return {};
    QElapsedTimer elapsed;
    elapsed.start();
    while (!command.waitForFinished(200) && command.state() != QProcess::NotRunning) {
        if (QThread::currentThread()->isInterruptionRequested() || elapsed.elapsed() > timeout
            || command.bytesAvailable() > 1024 * 1024) {
            command.kill();
            command.waitForFinished(2000);
            return {};
        }
    }
    return {command.exitStatus() == QProcess::NormalExit && command.exitCode() == 0,
            QString::fromUtf8(command.readAll()).remove('\r').trimmed()};
}

QString installError(const QString &message)
{
    if (message.contains("NO_MATCHING_ABIS") || message.contains("CPU_ABI_INCOMPATIBLE"))
        return "Este APK exige outra arquitetura. Procure a versão x86_64 ou universal do aplicativo.";
    if (message.contains("UPDATE_INCOMPATIBLE") || message.contains("INCONSISTENT_CERTIFICATES"))
        return "A assinatura não corresponde à instalação atual. Os dados foram preservados.";
    if (message.contains("OLDER_SDK"))
        return "Este aplicativo exige uma versão mais recente do Android.";
    if (message.contains("VERSION_DOWNGRADE"))
        return "O Android já tem uma versão mais nova. Abra essa versão no celular virtual.";
    if (message.contains("INSUFFICIENT_STORAGE"))
        return "O armazenamento do Android está cheio. Libere espaço no celular virtual.";
    if (message.contains("MISSING_SPLIT"))
        return "Este pacote está incompleto. Use o APK universal do aplicativo.";
    const auto code = QRegularExpression("INSTALL_[A-Z_]{3,80}").match(message).captured();
    return code.isEmpty() ? QStringLiteral("O Android não confirmou a instalação. Confira o arquivo e tente novamente.")
                          : QStringLiteral("O Android recusou o APK (%1).").arg(code);
}
} // namespace

QString Device::install(const QString &package, const QString &apk, bool known,
                        const std::function<void(QString)> &status) const
{
    // Only validated package IDs and internally generated names reach the guest shell.
    const bool bootOnly = package.isEmpty() && apk.isEmpty();
    const bool launchOnly = known && apk.isEmpty() && validId(package);
    if (!transport || !server || (!bootOnly && !launchOnly
        && (!validId(package) || !apk.endsWith("/package.apk"))))
        return "Identificador de aplicativo ou sessão inválido.";

    auto shell = [this](const QStringList &args, int timeout = 5000) {
        return run(adbArguments(QStringList{"shell"} + args), timeout);
    };
    QElapsedTimer elapsed;
    elapsed.start();
    bool booted = false;
    bool warned = false;
    while (elapsed.elapsed() < (accelerated ? 300000 : 3600000)) {
        if (QThread::currentThread()->isInterruptionRequested()) return "Instalação cancelada.";
        if (!accelerated && !warned && elapsed.elapsed() >= 60000) {
            warned = true;
            status("Sem aceleração, o Android pode levar dezenas de minutos para iniciar pela primeira vez.");
        }
        auto state = run(adbArguments({"get-state"}), 3000);
        if (!state.ok || state.text != "device") {
            run({"-P", QString::number(server), "connect", serial()}, 5000);
            if (state.text.contains("unauthorized", Qt::CaseInsensitive))
                status("Autorize a depuração no Android virtual para continuar.");
        }
        const auto ready = shell({"getprop", "sys.boot_completed"});
        if (ready.ok && ready.text == "1") {
            const auto animation = shell({"getprop", "init.svc.bootanim"});
            if (animation.ok && animation.text != "running") { booted = true; break; }
        }
        if (ready.text.contains("unauthorized", Qt::CaseInsensitive))
            status("Autorize a depuração no Android virtual para continuar.");
        for (int i = 0; i < 15 && !QThread::currentThread()->isInterruptionRequested(); ++i)
            QThread::msleep(100);
    }
    if (!booted)
        return "O Android não confirmou a inicialização. Conclua a primeira configuração, confira a depuração no celular virtual e tente novamente.";

    if (bootOnly) return {};

    auto installed = [&] {
        const auto path = shell({"pm", "path", package}, accelerated ? 8000 : 60000);
        return path.ok && path.text.startsWith("package:") && path.text.contains(".apk");
    };
    if (!known || !installed()) {
        if (launchOnly)
            return "O aplicativo não foi encontrado neste Android. Abra o APK novamente para reinstalá-lo.";
        status("Instalando o aplicativo no Android…");
        // Buildroot's adb install reads the entire APK into RAM. Stream it
        // instead, and let Android's package manager validate the signed APK.
        const auto remote = "/data/local/tmp/seven-" + QUuid::createUuid().toString(QUuid::Id128) + ".apk";
        const auto pushed = run(adbArguments({"push", apk, remote}), 300000);
        if (!pushed.ok) {
            shell({"rm", "-f", remote});
            return "Falha ao enviar o aplicativo. Verifique o espaço disponível no Android.";
        }
        const auto result = shell({"pm", "install", "-r", remote}, 300000);
        shell({"rm", "-f", remote});
        if (!result.ok || !result.text.split('\n').contains("Success") || !installed())
            return installError(result.text);
    }
    status("Abrindo o aplicativo… Desbloqueie a tela do Android se solicitado.");
    shell({"input", "keyevent", "224"}, 15000); // KEYCODE_WAKEUP never unlocks the device.
    const QStringList intent{"-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER"};
    const auto resolved = shell(QStringList{"cmd", "package", "resolve-activity", "--brief"}
                                + intent + QStringList{"-p", package}, 60000);
    const auto component = resolved.text.section('\n', -1).trimmed();
    // An activity alias may belong to another Java namespace. Only allow
    // a class name within the exact package Android has just installed.
    static const QRegularExpression componentName(R"(\A\.?[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*\z)");
    if (!resolved.ok || !component.startsWith(package + '/')
        || !componentName.match(component.mid(package.size() + 1)).hasMatch())
        return "O aplicativo está instalado, mas o Android não encontrou uma tela inicial.";
    const auto start = shell(QStringList{"am", "start", "-W"} + intent
                             + QStringList{"-n", component}, accelerated ? 90000 : 240000);
    if (!start.ok || start.text.contains("Error:") || start.text.contains("Exception"))
        return "O Android instalou o aplicativo, mas recusou a abertura da tela inicial.";
    // Old apps can first open Android's permission review. Never answer
    // that dialog for the user or hide it behind a premature timeout.
    if (start.text.contains("Status: ok") && !start.text.contains("ReviewPermissionsActivity")) return {};
    QElapsedTimer launch;
    launch.start();
    bool reviewing = false;
    while (launch.elapsed() < (reviewing ? 180000 : 30000)) {
        if (QThread::currentThread()->isInterruptionRequested()) return "Abertura cancelada.";
        const auto top = shell({"dumpsys", "activity", "activities", "|", "grep", "-m", "1",
                                "ResumedActivity"}, 12000);
        if (top.ok && top.text.contains(" " + package + "/")) return {};
        if (!reviewing && top.text.contains("ReviewPermissionsActivity")) {
            reviewing = true;
            status("Confira as permissões solicitadas na tela do Android para continuar.");
        }
        QThread::msleep(750);
    }
    return "O aplicativo está instalado, mas o Android não confirmou a abertura.";
}
