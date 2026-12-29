#include "Device.hpp"

#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QProcess>
#include <QRegularExpression>
#include <QThread>
#include <sys/stat.h>

namespace {
constexpr auto runtime = "/usr/bin/waydroid";
constexpr auto unit = "seven-android-prepare.service";
constexpr auto systemctl = "/usr/bin/systemctl";

QString read(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? QString::fromUtf8(file.read(256)).trimmed() : QString();
}

struct Command {
    bool ok;
    QString output;
    bool storageFull = false;
};

Command call(const QString &program, const QStringList &args, int limit, const Device::Progress &report = {})
{
    QProcess proc;
    proc.setStandardInputFile(QProcess::nullDevice());
    proc.setChildProcessModifier([] { ::umask(0022); });
    proc.start(program, args);
    if (!proc.waitForStarted(5000)) return {false, {}};
    QElapsedTimer timer;
    timer.start();
    int previous = -1;
    while (!proc.waitForFinished(250) && proc.state() != QProcess::NotRunning) {
        if (QThread::currentThread()->isInterruptionRequested() || timer.elapsed() > limit) {
            proc.kill();
            proc.waitForFinished(2000);
            if (report) {
                QProcess::execute(systemctl, {"--no-ask-password", "--no-block", "stop", unit});
            }
            return {false, {}};
        }
        if (report) {
            const int value = qBound(0, read("/run/seven-android/progress").toInt(), 100);
            if (value != previous) report(value < 96 ? "Baixando e verificando o Android…" : "Configurando o Android…", value);
            previous = value;
        }
    }
    const auto output = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const bool storageFull = output.contains("INSTALL_FAILED_INSUFFICIENT_STORAGE")
        || proc.readAllStandardError().contains("INSTALL_FAILED_INSUFFICIENT_STORAGE");
    return {proc.exitStatus() == QProcess::NormalExit && proc.exitCode() == 0, output, storageFull};
}

Command waydroid(QStringList args, int limit = 45000)
{
    args.prepend("-q");
    return call(runtime, args, limit);
}

bool paused(int milliseconds)
{
    if (QThread::currentThread()->isInterruptionRequested()) return false;
    QThread::msleep(milliseconds);
    return true;
}

// PackageInstaller commits asynchronously. A new code path and the expected
// version distinguish a successful replacement from the old installed app.
Command version(const QString &id)
{
    auto result = waydroid({"app", "version", id});
    if (!result.output.isEmpty() && !Device::validToken(result.output)) result.ok = false;
    return result;
}

QString launcher(const QString &id)
{
    const auto apps = waydroid({"app", "list"});
    if (!apps.ok) return {};
    bool selected = false;
    QString label;
    for (const auto &line : apps.output.split('\n')) {
        if (line.startsWith("Name: ")) {
            label = line.mid(6).simplified().left(80);
            selected = false;
        } else if (line.startsWith("packageName: ")) {
            selected = line.mid(13) == id;
        } else if (selected && line.trimmed() == "android.intent.category.LAUNCHER") {
            return label.isEmpty() ? id : label;
        }
    }
    return {};
}
} // namespace

bool Device::validId(const QString &id)
{
    static const QRegularExpression pattern(R"(\A[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+\z)");
    return id.size() <= 255 && pattern.match(id).hasMatch();
}

bool Device::validToken(const QString &token)
{
    static const QRegularExpression pattern(R"(\A[0-9]{1,20} [0-9a-f]{64}\z)");
    return pattern.match(token).hasMatch();
}

bool Device::ready()
{
    return read("/var/lib/waydroid/.seven-ready") == "seven-android-1"
        && QFileInfo("/var/lib/waydroid/waydroid.cfg").isFile()
        && QFileInfo("/var/lib/waydroid/rootfs").isDir()
        && QFileInfo("/usr/share/waydroid-extra/images/system.img").isFile()
        && QFileInfo("/usr/share/waydroid-extra/images/vendor.img").isFile();
}

bool Device::nativeAbi(const QStringList &abis)
{
    return abis.isEmpty() || abis.contains("x86_64") || abis.contains("x86");
}

bool Device::armOnly(const QStringList &abis)
{
    for (const auto &abi : abis)
        if (abi != "arm64-v8a" && abi != "armeabi-v7a") return false;
    return !abis.isEmpty();
}

QString Device::checkArchitecture(const QStringList &abis)
{
    if (nativeAbi(abis)) return {};
    const QString incompatible = "O Android não confirmou suporte a esta arquitetura. Escolha um APK x86, x86-64 ou universal.";
    if (!armOnly(abis)) return incompatible;
    // Seven runs on x86. Android must report both a matching ABI and a
    // configured native bridge. Do not set properties or load that library here.
    const auto supported = waydroid({"prop", "get", "ro.product.cpu.abilist"});
    if (!supported.ok || supported.output.isEmpty()) return incompatible;
    const auto available = supported.output.split(',');
    bool matches = false;
    for (const auto &abi : abis)
        if (available.contains(abi)) matches = true;
    if (!matches) return incompatible;
    const auto bridge = waydroid({"prop", "get", "ro.dalvik.vm.native.bridge"});
    static const QRegularExpression soname(R"(\Alib[A-Za-z0-9][A-Za-z0-9_+-]*\.so\z)");
    if (!bridge.ok || !soname.match(bridge.output).hasMatch()) return incompatible;
    return {};
}

QString Device::prepare(const Progress &report)
{
    if (ready()) return {};
    const auto result = call(systemctl, {"--no-ask-password", "start", unit}, 3600000, report);
    if (result.ok && ready()) return {};
    const auto error = read("/run/seven-android/error");
    if (error == "space") return "Espaço insuficiente para preparar o Android.";
    if (error == "network") return "Falha no download. Confira a internet e a data do computador.";
    if (error == "hash") return "A imagem Android não passou na verificação de integridade.";
    if (error == "binder") return "Este kernel não possui o BinderFS exigido pelo Android.";
    if (error == "existing") return "Já existe uma configuração Android diferente no sistema. Os dados foram preservados.";
    return "Falha ao preparar o Android. Consulte o serviço seven-android-prepare.";
}

QString Device::start(const Progress &report)
{
    if (!ready()) return "Prepare o Android antes de abrir aplicativos.";
    // The first query also activates the container manager over D-Bus.
    // On a cold boot this can exceed the timeout for a running service.
    const auto status = waydroid({"status"}, 60000);
    if (!status.ok) return "Não foi possível consultar o serviço do Android.";
    if (!status.output.contains("Session:\tRUNNING")) {
        QProcess session;
        session.setProgram(runtime);
        session.setArguments({"session", "start"});
        session.setStandardInputFile(QProcess::nullDevice());
        session.setStandardOutputFile(QProcess::nullDevice());
        session.setStandardErrorFile(QProcess::nullDevice());
        session.setChildProcessModifier([] { ::umask(0022); });
        if (!session.startDetached()) return "Não foi possível iniciar a sessão Android.";
    }
    QElapsedTimer timer;
    timer.start();
    qint64 checked = 0;
    do {
        if (timer.elapsed() - checked > 45000) {
            checked = timer.elapsed();
            const auto state = waydroid({"status"});
            if (state.ok && (state.output.contains("Session:\tSTOPPED") || state.output.contains("Container:\tSTOPPED")))
                return "O Android foi interrompido. Verifique o serviço waydroid-container e tente novamente.";
            report("Aguardando os serviços do Android…", -1);
        }
        const auto boot = waydroid({"prop", "get", "sys.boot_completed"});
        if (boot.ok && boot.output == "1") {
            const auto multi = waydroid({"prop", "get", "persist.waydroid.multi_windows"});
            if (multi.ok && multi.output == "true") return {};
            return "O Android não ativou as janelas do Seven OS. Reinicie a sessão.";
        }
    } while (timer.elapsed() < 1800000 && paused(1000));
    return "O Android não iniciou a tempo. Tente novamente.";
}

Device::Result Device::open(const App &app, const Progress &report)
{
    Result out;
    const auto fail = [&out](const QString &message) { out.error = message; return out; };
    if (!validId(app.id) || (!app.path.isEmpty() && (!QFileInfo(app.path).isAbsolute()
            || !app.path.endsWith("/package.apk") || !QFileInfo(app.path).isFile())))
        return fail("Aplicativo inválido.");
    if (!ready()) return fail("Prepare o Android antes de abrir aplicativos.");
    if (const auto error = checkArchitecture(app.abis); !error.isEmpty()) return fail(error);
    const auto before = version(app.id);
    if (!before.ok) return fail("Não foi possível verificar os aplicativos instalados.");
    if (app.path.isEmpty()) {
        if (!validToken(app.previousToken) || app.previousToken != before.output) {
            out.missing = true;
            return fail("O aplicativo foi removido ou alterado. Abra o APK para reinstalá-lo.");
        }
        out.token = before.output;
    } else {
        if (app.versionCode.isEmpty()) return fail("Não foi possível confirmar a versão do APK.");
        report("Instalando o aplicativo…", -1);
        const auto installed = waydroid({"app", "install", app.path}, 180000);
        if (!installed.ok || installed.storageFull)
            return fail(installed.storageFull ? "Espaço insuficiente para instalar este aplicativo."
                                              : "O Android recusou o APK. Confira a assinatura e a compatibilidade do arquivo.");
        QElapsedTimer timer;
        timer.start();
        do {
            const auto after = version(app.id);
            if (after.ok && !after.output.isEmpty() && before.output != after.output &&
                after.output.section(' ', 0, 0) == app.versionCode) {
                out.token = after.output;
                break;
            }
        } while (timer.elapsed() < 90000 && paused(750));
        if (out.token.isEmpty()) return fail("O Android não confirmou a instalação. Verifique a versão e a assinatura do APK.");
    }
    // Play services is a background package. A verified installation token
    // does not prove the presence of privileged Google framework components.
    if (app.id == "com.google.android.gms") {
        const auto framework = version("com.google.android.gsf");
        if (!framework.ok)
            out.notice = "Serviço instalado. Não foi possível consultar o Google Services Framework.";
        else if (framework.output.isEmpty())
            out.notice = "Serviço instalado. Falta o Google Services Framework. Alguns recursos podem não funcionar.";
        else
            out.notice = "Serviço instalado. O Google Services Framework está presente. A sincronização depende da configuração do Android.";
        return out;
    }
    report("Abrindo em uma janela do Seven OS…", -1);
    for (int i = 0; i < 5; ++i) {
        out.label = launcher(app.id);
        if (!out.label.isEmpty() || !paused(500)) break;
    }
    if (out.label.isEmpty()) return fail("O aplicativo está instalado, mas não possui uma tela de abertura disponível.");
    // Android verifies the signature when it installs a package. Recheck the
    // accepted revision after launcher discovery before dispatching to it.
    const auto current = version(app.id);
    if (!current.ok || current.output != out.token) {
        out.missing = current.ok;
        return fail("O Android não confirmou o aplicativo. Abra o APK novamente.");
    }
    if (!waydroid({"app", "launch", app.id}, 30000).ok)
        return fail("O Android não conseguiu abrir este aplicativo.");
    return out;
}
