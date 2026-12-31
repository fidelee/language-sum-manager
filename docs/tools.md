# 83 项工具速查

[安装与下载](../README.md) · [使用手册](usage.md) · [三平台插件实测](plugin-switch-v0.2.1.md) · [安装与升级记录](verification.md)

**按 ID 安装，按命令名运行。** 例如 GitHub CLI 的 ID 是 `github-cli`，安装后的命令是 `gh`。运行 `lsm`，搜索表中的 ID，按 `Enter` 切到表格，再按 `s` 查看版本。按 `Tab` 切到版本表格，选中版本后按 `i` 安装并设为用户默认。更多按键见[使用手册](usage.md#第一次使用)。

也可以用命令查询并安装 GitHub CLI。

```sh
lsm search github-cli --range 0,3
lsm use github-cli@latest
lsm exec -- gh --version
```

已加载 Shell 集成时，可直接运行表中的命令。未初始化时，在命令前加 `lsm exec --` 和一个空格。Windows 批处理入口请带上 `.cmd` 或 `.bat` 扩展名，例如 `lsm exec -- clojure.cmd --version`。数据库版本检查不会启动服务，安装器帮助也不会部署完整环境。两个平台实际使用的版本见[切换实测表](plugin-switch.md)。

[语言与运行时（31）](#语言与运行时) · [编译器与构建工具（16）](#编译器与构建工具) · [开发环境与编辑器（7）](#开发环境与编辑器) · [终端与运维（12）](#终端与运维) · [数据库与缓存（5）](#数据库与缓存) · [文档与语言服务（9）](#文档与语言服务) · [WebAssembly（3）](#webassembly)

## 语言与运行时

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `bun` | Bun，JavaScript / TypeScript | `bun --version` |
| `cangjie` | 仓颉 Cangjie SDK | `cjc -v` |
| `clojure` | Clojure CLI，先选 JDK | `clojure -Sdescribe` |
| `crystal` | Crystal | `crystal --version` |
| `deno` | Deno，JavaScript / TypeScript | `deno --version` |
| `dlang` | D 语言工具链 | `dmd --version` |
| `dotnet` | .NET SDK | `dotnet --version` |
| `elixir` | Elixir，先安装兼容的 Erlang/OTP | `elixir --version` |
| `erlang` | Erlang/OTP，打印 OTP 版本后退出 | `erl -noshell -eval 'erlang:display(erlang:system_info(otp_release)),halt().'` |
| `gleam` | Gleam | `gleam --version` |
| `go` | Go | `go version` |
| `goplus` | Go+，使用 `xgo`。建议先选 Go | `xgo version` |
| `groovy` | Apache Groovy，先选 JDK | `groovy --version` |
| `jdk` | Java，BellSoft Liberica JDK / NIK | `java -version` |
| `julia` | Julia | `julia --version` |
| `kotlin` | Kotlin，示例使用 JVM 编译器，先选 JDK | `kotlinc -version` |
| `lua` | Lua | `lua -v` |
| `moonbit` | MoonBit，构建核心库见下文 | `moon version` |
| `nim` | Nim | `nim --version` |
| `node` | Node.js，JavaScript 运行时 | `node --version` |
| `odin` | Odin | `odin version` |
| `perl` | Perl | `perl --version` |
| `php` | PHP | `php -v` |
| `pypy` | PyPy，使用官方 Python 3 发行包 | `pypy3 --version` |
| `python` | Python | `python --version` |
| `r` | R | `R --version` |
| `ruby` | Ruby | `ruby --version` |
| `rust` | Rust 编译器，可直接验证 `rustc` | `rustc -V` |
| `scala` | Scala 2 / Scala 3 | `scala -version` |
| `v` | V 语言 | `v version` |
| `zig` | Zig | `zig version` |

## 编译器与构建工具

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `bazel` | Bazel | `bazel --version` |
| `clang` | Clang，C / C++ | `clang --version` |
| `cmake` | CMake | `cmake --version` |
| `codon` | Codon，Python 编译器 | `codon --version` |
| `coursier` | Coursier，JVM 依赖管理 | `cs version` |
| `flutter` | Flutter SDK，需要 Git，部分版本首次启动还会下载 Dart | `flutter --version --no-version-check` |
| `gcc` | GCC，GNU C 编译器 | `gcc --version` |
| `gradle` | Gradle，先选兼容的 JDK | `gradle --version` |
| `gxx` | G++，GNU C++ 编译器 | `g++ --version` |
| `lfortran` | LFortran，Fortran 编译器 | `lfortran --version` |
| `llvm-mingw` | LLVM-MinGW，示例目标是 Windows ARM64 | `aarch64-w64-mingw32-clang --version` |
| `maven` | Apache Maven，先选 JDK | `mvn --version` |
| `ninja` | Ninja | `ninja --version` |
| `protoc` | Protocol Buffers 编译器，protoc | `protoc --version` |
| `sdkmanager` | Android SDK 工具，版本输出可能提示改用 `android sdk` | `sdkmanager --version` |
| `thrift-compiler` | Apache Thrift 编译器 | `thrift --version` |

## 开发环境与编辑器

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `cygwin` | Cygwin 官方安装器，Windows x64 | `setup-x86_64 --help` |
| `git-win` | PortableGit，需要 `lsm setup git-win` | `git --version` |
| `miniconda` | Miniconda，需要 `lsm setup miniconda` | `conda --version` |
| `msys2` | MSYS2 官方安装器，Windows x64 | `msys2-installer --help` |
| `neovim` | Neovim | `nvim --version` |
| `rustup` | Rust 工具链安装器，仅查看版本 | `rustup-init --version` |
| `vscode` | Visual Studio Code | `code --version` |

## 终端与运维

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `agg` | asciinema agg，终端录像转 GIF | `agg --version` |
| `asciinema` | asciinema，终端录制。用帮助输出验证启动 | `acast --help` |
| `fd` | fd，文件查找 | `fd --version` |
| `fzf` | fzf，模糊查找 | `fzf --version` |
| `github-cli` | GitHub CLI，gh | `gh --version` |
| `gsudo` | Windows 权限工具，仅查询版本 | `gsudo --version` |
| `kubectl` | kubectl，Kubernetes CLI | `kubectl version --client` |
| `lazydocker` | Lazydocker | `lazydocker --version` |
| `lazygit` | Lazygit | `lazygit --version` |
| `ripgrep` | ripgrep，rg | `rg --version` |
| `upx` | UPX | `upx --version` |
| `vhs` | VHS，终端录制 | `vhs --version` |

## 数据库与缓存

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `garnet` | Garnet，2.2.15 需要 .NET 10 | `GarnetServer --help` |
| `mongodb` | MongoDB 服务端程序 | `mongod --version` |
| `mysql` | MySQL 客户端 | `mysql --version` |
| `postgresql` | PostgreSQL 命令行客户端 | `psql --version` |
| `redka` | Redka，查看命令行帮助 | `redka --help` |

## 文档与语言服务

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `ffmpeg` | FFmpeg | `ffmpeg -version` |
| `served` | serve-d，D 语言服务器 | `serve-d --version` |
| `tinymist` | Tinymist，Typst 语言服务器 | `tinymist --version` |
| `tree-sitter` | Tree-sitter，语法解析 CLI | `tree-sitter --version` |
| `typst` | Typst | `typst --version` |
| `typst-lsp` | Typst LSP | `typst-lsp --version` |
| `typst-preview` | Typst Preview | `typst-preview --version` |
| `v-analyzer` | V Analyzer，V 语言服务器 | `v-analyzer --version` |
| `zls` | ZLS，Zig 语言服务器 | `zls --version` |

## WebAssembly

| 插件 ID | 工具与前置条件 | 验证命令 |
| --- | --- | --- |
| `wasmedge` | WasmEdge 运行时 | `wasmedge --version` |
| `wasmer` | Wasmer 运行时 | `wasmer --version` |
| `wasmtime` | Wasmtime 运行时 | `wasmtime --version` |

## 需要额外步骤的工具

- **Miniconda 和便携 Git**。运行 `lsm use miniconda@latest --require-checksum`，再执行 `lsm setup miniconda`。Windows 便携 Git 同样先运行 `lsm use git-win@latest --require-checksum`，再运行 `lsm setup git-win`。`setup` 会执行已下载的安装器，执行前请确认信任来源。每个版本需单独初始化。Wine 下的 `git-win` 会解开已校验的便携包并检查 `git --version`，跳过不兼容的 MSYS2 初始化。
- **MoonBit**。`lsm use moonbit@latest` 后可执行 `moon version`。若要构建核心库，确认来源可信后运行 `lsm setup moonbit`。
- **Rust**。要直接获得编译器可用 `lsm use rust@latest`。`lsm use rustup@latest` 只提供 `rustup-init`。继续执行安装向导会改变用户的 Rust 环境。
- **JVM 工具**。先用 `lsm search jdk` 查找项目兼容的 Java 版本，再选 JDK 和相应工具。例如 `lsm use jdk@latest`、`lsm use maven@latest`、`lsm exec -- mvn --version`。
- **Garnet**。Garnet 2.2.15 需要 .NET 10，可先运行 `lsm use dotnet@10.0.405`。
- **Flutter**　在精简 Linux 环境中，先用 `command -v git curl unzip which` 检查依赖。Flutter 1.22 在 Debian 下首次启动还会下载 Dart。若出现 `Cannot find executable for which`，Debian 13 的 `debianutils` 提供了 `which`。在 Wine 下，`where git` 能找到程序时，旧版启动脚本使用的 `where /Q git` 仍可能返回失败。
- **.NET SDK**。版本来自微软的发行索引。对带官方 SHA-512 的 `builds.dotnet.microsoft.com/dotnet/Sdk/` 发行包，优先从微软 `dotnetcli.blob.core.windows.net` 的相同路径下载，传输失败后重试原地址。摘要不符时停止，安装清单保留实际下载来源和本地 SHA-256。
- **R**。在 PowerShell 中请用 `R.exe --version` 或 `lsm exec -- R --version`，避免 `R` 命中 PowerShell 的命令别名。
- **Cygwin 和 MSYS2**。lsm 只管理上游提供的安装程序。后续通过安装向导部署的内容由各自的工具管理。
- **Windows x64**。Clojure CLI 使用 PowerShell 加载所选版本的模块。DMD 选择 `windows/bin64`。PHP 需要与其编译版本匹配的 Visual C++ x64 运行库，测试 PHP 8.6.1 时使用了 14.52。Elixir 需先选择与安装包匹配的 Erlang/OTP。

## 怎样确认目标平台有包？

```sh
lsm search node --target linux-arm64 --range 0,2
lsm search python --target macos-x64 --range 0,2
lsm search git-win --target windows-x64 --range 0,2
```

支持 lsm 的平台和上游发布工具的平台可能不同。`--target` 仅预览候选下载，`lsm use` 仍按本机系统和架构安装。部分工具通过内置 Rattler 从 conda-forge 解析依赖，无需另装 Pixi。候选包能否安装还取决于依赖能否同时满足。

表中 83 个 ID 来自 lsm 0.1.6 内置清单。运行 `lsm plugins --json` 可查看本机来源和本地扩展。[上游地址样本](plugin-checks.json)和[71 项实装记录](install-results.json)保留了 0.1.0 至 0.1.1 的历史数据，各工具的实测平台见[验证记录](verification.md)。
