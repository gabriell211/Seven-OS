.pragma library

// Presentation only. Only the service decides which tools are offered.
// Each entry pairs a short label (empty for packaged SVGs) with search terms.
const sections = {
    "Linguagens": {
        color: "#2662bb",
        apps: {
            "nodejs": ["", "node js node.js javascript npm gerenciador de pacotes"],
            "python3-venv": ["", "python 3 interpretador scripts ambientes virtuais venv"],
            "build-essential": ["", "c++ cpp g++ gcc compilador c mais mais make"],
            "cargo": ["", "rust rustc compilador gerenciador de pacotes"],
            "golang-go": ["Go", "go golang compilador"],
            "default-jdk": ["JDK", "java javac openjdk compilador"],
            "php-cli": ["PHP", "php interpretador scripts"],
            "ruby-full": ["Rb", "ruby interpretador gems"],
            "lua5.4": ["Lua", "lua interpretador scripts"],
            "perl": ["Pl", "perl interpretador scripts"],
            "r-base": ["R", "estatística ciência de dados"],
            "mono-devel": ["C#", "c# csharp c sharp dotnet .net mono"],
            "elixir": ["Ex", "elixir erlang"]
        }
    },
    "Editores e IDEs": {
        color: "#5742ba",
        apps: {
            "code": ["", "vs code vscode vs-code editor de código ide depurador"],
            "geany": ["", "editor de código ide"],
            "idle": ["ID", "python 3 editor ide"],
            "vim": ["Vi", "editor de texto vi"],
            "neovim": ["Nv", "editor de texto nvim"],
            "emacs-gtk": ["Em", "editor de texto gnu emacs"],
            "codeblocks": ["CB", "editor ide code blocks c++ cpp"],
            "qtcreator": ["Qt", "editor ide qt creator c++ qml"],
            "kdevelop": ["Kd", "editor ide kde c++"],
            "gnome-builder": ["Gb", "editor ide gnome builder"],
            "jupyter-notebook": ["Jy", "python cadernos ciência de dados"]
        }
    },
    "Compilação": {
        color: "#a3432b",
        apps: {
            "cmake": ["", "compilação projetos c++"],
            "python3-dev": ["Py", "python 3 desenvolvimento cabeçalhos extensões"],
            "maven": ["Mv", "java mvn compilação"],
            "gradle": ["Gr", "java android compilação"],
            "clang": ["Cl", "compilador llvm c++ cpp"],
            "ninja-build": ["Nj", "ninja compilação build"],
            "meson": ["Me", "meson projetos build"],
            "nasm": ["Asm", "assembly montador x86"],
            "gfortran": ["F", "fortran compilador"]
        }
    },
    "Pacotes": {
        color: "#a3346a",
        apps: {
            "python3-pip": ["pip", "python 3 gerenciador de pacotes"],
            "composer": ["Co", "php gerenciador de pacotes"],
            "yarnpkg": ["Yn", "yarn javascript gerenciador de pacotes"]
        }
    },
    "Bancos de dados": {
        color: "#087775",
        apps: {
            "sqlite3": ["", "sqlite sql banco de dados"],
            "postgresql": ["", "postgres psql sql banco de dados servidor"],
            "sqlitebrowser": ["DB", "sqlite sql banco de dados visual"],
            "redis-server": ["Re", "redis banco de dados servidor cache"],
            "mariadb-client": ["Ma", "maria db mysql sql banco de dados cliente"]
        }
    },
    "Versionamento": {
        color: "#ad4e10",
        apps: {
            "git": ["", "controle de versão versionamento repositório"],
            "gitg": ["Gg", "git histórico controle de versão repositório"],
            "gh": ["gh", "github git controle de versão repositório"],
            "subversion": ["svn", "controle de versão repositório svn"]
        }
    },
    "Contêineres": {
        color: "#196ba9",
        apps: {
            "docker.io": ["", "docker engine contêineres containers imagens"],
            "podman": ["Pd", "contêineres containers imagens"]
        }
    },
    "Ferramentas": {
        color: "#455980",
        apps: {
            "gdb": ["Gdb", "depurador gnu debug"],
            "valgrind": ["Vg", "depuração memória desempenho"],
            "jq": ["jq", "json filtros terminal"],
            "shellcheck": ["Sh", "shell bash scripts verificação"],
            "android-sdk": ["SDK", "android desenvolvimento móvel"],
            "adb": ["adb", "android depuração usb"],
            "rustfmt": ["Rs", "rust formatação código"]
        }
    }
}

const tools = {}
for (const group of Object.keys(sections)) {
    const section = sections[group]
    for (const id of Object.keys(section.apps)) {
        const entry = section.apps[id]
        tools[id] = { group: group, label: entry[0], keywords: entry[1], color: section.color }
    }
}

function profile(app) {
    if (!app || app.category !== "Desenvolvimento") return null
    if (Object.prototype.hasOwnProperty.call(tools, app.id)) return tools[app.id]
    return { group: "Ferramentas", label: app.title.slice(0, 2).toUpperCase(),
             keywords: "", color: sections["Ferramentas"].color }
}

function groups(apps) {
    const available = apps.map(profile).filter(Boolean).map(tool => tool.group)
    return Object.keys(sections).filter(group => available.includes(group))
}

function searchTerms(app) {
    const tool = profile(app)
    return tool ? tool.group + " " + tool.keywords + " programação programar" : ""
}
