# Seven Windows Compatibility

Seven OS supports a Windows compatibility architecture in userspace instead of
placing the Windows ABI inside the Seven Kernel.

## Components

`seven-winexec` is the stable entry point for Windows applications. It:

- accepts `.exe` and `.msi` files;
- routes MSI packages through `msiexec`;
- creates an isolated Wine prefix for each application/installer path;
- allows the desktop launcher to reuse an existing prefix through
  `SEVEN_WINDOWS_PREFIX`;
- keeps Wine menu generation disabled so Seven Desktop owns application
  integration;
- exposes `--status`, `--prefix` and `--version` diagnostics.

At boot, `systemd-binfmt` reads `/usr/lib/binfmt.d/70-seven-win.conf` to
register PE and MSI handlers. The launcher converts MSI paths to Windows paths
using `winepath.exe` in the destination prefix before invoking `msiexec`.

## Display options in Aura 0.2

The default path uses Wine 11 in the current Wayland session. For a program
that depends on X11, close any instances using the same prefix and run

```sh
seven-winexec --x11 "/path/to/program.exe"
seven-winexec --x11 --software "/path/to/installer.msi"
seven-winexec --software "/path/to/program.exe"
seven-winexec --status
```

The optional backend starts Xwayland in a window with Openbox, a per-session
authority cookie and TCP listening disabled. It needs a graphical session
and the Xwayland tools included in the Cloud image. Software rendering
requests Mesa's CPU OpenGL path. Performance depends on the driver and CPU.
A render node alone does not demonstrate hardware acceleration. A Wine
prefix keeps application settings separate but does not sandbox untrusted
programs. Use only software you trust.

The test program in `tests/win-graphics.c` creates a Win32 window, selects
a pixel format, renders with OpenGL and checks a pixel on readback. Build
it with MinGW for each architecture and link opengl32, gdi32 and user32.
Run only in a disposable session as it writes a test string to the clipboard.

## Kernel support

The Seven kernel build enables:

```text
CONFIG_BINFMT_SCRIPT=y
CONFIG_BINFMT_MISC=y
CONFIG_NTSYNC=y
```

`NTSYNC` provides kernel primitives that a compatible Wine runtime can use to
implement Windows NT synchronization more efficiently.

## Runtime

The compatibility entry point is intentionally separated from the Wine
runtime. This keeps the Seven interface stable while allowing the runtime to be
upgraded independently.

Seven currently targets **Wine 11.0**. Buildroot 2026.08 ships Wine 11.0 but
normally restricts its target package to i386. During the Seven build,
`scripts/patch-buildroot-wine.py` applies a narrow, version-aware adjustment
that enables the package for the Seven x86_64 target and configures Wine's new
WoW64 build with:

```text
--enable-archs=x86_64,i386
--with-mingw=llvm-mingw
```

The build downloads a pinned LLVM-MinGW 20260922 UCRT toolchain, validates its
SHA-256, and exposes both the i686 and x86_64 PE compilers to Wine. This lets a
64-bit Seven userspace build the PE components needed for both Win32 and Win64
applications without requiring a 32-bit Seven userspace.

The resulting image is required to contain `/usr/bin/wine`,
`/usr/bin/seven-winexec` and `/usr/bin/seven-wininstall`. The build aborts
if any of them is missing.

Buildroot selects Wayland and audio integration according to its package
configuration. A successful console probe does not establish compatibility
with any particular desktop application, graphics API or game.

## Prefix layout

By default:

```text
~/.local/share/seven/windows/apps/
└── <application>-<path-id>/
    ├── drive_c/
    ├── dosdevices/
    ├── system.reg
    ├── user.reg
    └── userdef.reg
```

A Seven Desktop launcher can bind an installed application to an existing
prefix:

```sh
SEVEN_WINDOWS_PREFIX="$HOME/.local/share/seven/windows/apps/example" \
  seven-winexec "/path/to/program.exe"
```

The packaged defaults in `/etc/seven/seven-windows.conf` preserve explicit
environment settings, including `SEVEN_WINDOWS_PREFIX_ROOT`,
`SEVEN_WINDOWS_WINE_BINARY`, `SEVEN_WINDOWS_DEBUG` and `SEVEN_WINDOWS_ARCH`.
Use absolute paths for prefixes. Separate prefixes isolate Wine registry
settings and dependencies. Applications still have the user's file permissions.

## Validation

`bash seven/tests/test-seven-win.sh` checks argument forwarding, packaged
configuration and prefix selection using a disposable command recorder.
It cannot certify Windows execution.

The image test requires the pinned LLVM-MinGW toolchain and `wixl` on the
build host. Before creating the test root filesystem, run

```sh
bash seven/tests/build-win-smoke.sh "$LLVM_MINGW_DIR" \
    "$BUILDROOT_OUT/target/usr/libexec/seven-win-smoke"
```

Run `sh /usr/libexec/seven-win-smoke/run.sh` in the VM as the Seven user.
The test runs a Win64 console program, installs a Win32 program from an MSI
with the bundled installer and runs that installed copy. It requires the
expected output from both programs, verifies prefix reuse and removes its
temporary prefix. Require exit code 0 and the final line `SEVEN_WIN_SMOKE_OK`.

## Usage

```sh
# Install Windows software
seven-wininstall setup.exe
seven-wininstall package.msi

# Execute a Windows application
seven-winexec application.exe

# Inspect compatibility status and prefix selection
seven-winexec --status
seven-winexec --prefix setup.exe
seven-winexec --version
```

## Scope

This layer targets normal Win32/Win64 desktop software. Windows kernel drivers,
antivirus drivers, kernel anti-cheat components and software that requires a
real Windows NT kernel are outside the compatibility guarantee.

## Seven Aura 0.3

Dê dois cliques em EXE ou MSI na área de trabalho ou em Arquivos. Enter tem o mesmo efeito. A rota de abertura é seven-winexec e inclui a verificação do Seven Guard. O mesmo Wine usa WoW64 para programas de 32 e 64 bits. O modo gráfico alternativo continua disponível com a opção --x11 na linha de comando. O programa seven-wininstall permanece como atalho de compatibilidade para os scripts antigos.

A imagem preparada com seven/scripts/stage-windows.sh contém a árvore compartilhada do Wine Mono e as bibliotecas de compatibilidade do Visual C++. Para pacotes originais do Visual C++ consulte o site da Microsoft. A Seven Store não distribui esses pacotes. Veja [Programas do Windows](../docs/seven-store.md) e os testes de perfis em [win-smoke/components](../tests/win-smoke/components).

Para descobrir a pasta do ambiente, execute `seven-winexec --prefix "/caminho/do/programa.exe"`. Também é possível abrir um instalador oficial de dependências no mesmo ambiente pelo terminal, sem mudar as configurações globais. Substitua os dois caminhos pelos arquivos reais.

```sh
ambiente=$(seven-winexec --prefix "/caminho/do/programa.exe") &&
    SEVEN_WINDOWS_PREFIX="$ambiente" seven-winexec "/caminho/do/instalador.exe"
```
