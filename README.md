<h1 align="center">Language Sum Manager · lsm</h1>

<p align="center">
  <a href="https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.6"><strong>v0.2.6</strong></a>
  · macOS / Linux / Windows · x64 / ARM64<br><br>
  在终端输入 <code>lsm</code>，从 83 种语言和开发工具中选择一个，查看版本并安装。<br>
  同一台电脑上，老项目继续用 Node.js 20，新项目用 Node.js 22。
</p>

<p align="center">
  <a href="#一键安装"><strong>一键安装最新版</strong></a>
  · <a href="#手动安装">六个平台下载</a>
  · <a href="#怎样从旧版升级">从旧版升级</a>
  · <a href="#交互选版">交互选版</a>
  · <a href="#把工具和选中的版本带到另一台机器">导出与恢复</a>
  · <a href="docs/usage.md">使用手册</a>
  · <a href="docs/usage.md#命令和简写">33 个命令及简写</a>
  · <a href="docs/tools.md">83 项工具速查</a>
  · <a href="docs/plugin-switch-v0.2.3.md">三平台插件实测</a>
  · <a href="#源码结构">源码结构</a>
  · <a href="#常见问题">常见问题</a>
</p>

## 一键安装

复制对应命令即可安装 GitHub 上的[最新正式版](https://github.com/fidelee/language-sum-manager/releases/latest)。脚本自动识别系统和 x64 / ARM64 架构，下载并核对 SHA-256。无需登录 GitHub、安装 Git 或编译 Rust。

**macOS / Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh
```

**Windows · PowerShell（已实测 PowerShell 7）**

```powershell
irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1 | iex
```

看到 `Installed` 后，交互终端会提示选择语言和工具的安装及缓存目录。**首次安装直接回车**，macOS 和 Linux 使用 `~/.lsm`，Windows 使用 `%USERPROFILE%\.lsm`。也可以输入绝对路径，例如 `/Volumes/Dev/lsm` 或 `D:\Dev\lsm`。工具保存在所选目录的 `installed` 下，下载缓存保存在 `cache` 下。重装时回车会沿用上次选择，修改目录不会自动搬迁已有工具。

**重新打开同一种终端**。运行 `lsm --version` 确认显示 `lsm 0.2.6`，`lsm plugins` 列出可用工具，输入 `lsm` 打开交互菜单。已有旧版时，安装器会保留原文件，请按[升级说明](#怎样从旧版升级)确认替换。

[查看一键安装实测](docs/verification.md#一键安装实测) · [手动下载指定平台的安装包](#手动安装) · [Wine 兼容安装](#wine-兼容安装)

> **在 Wine 里运行 Windows ARM64 版时**，请用 [Wine 专用的 PowerShell 启动命令](#wine-兼容安装)，降低 PowerShell 异常退出的概率。原生 Windows 和历史 Wine 环境的测试结果见[测试记录](docs/verification.md)。

<details>
<summary><strong>安装位置、环境要求和脚本说明</strong></summary>

- macOS 和 Linux 默认安装到 `~/.local/bin/lsm`，Windows 安装到 `$HOME\.local\bin\lsm.exe`。可重复安装同一版本。
- macOS 检测到 zsh 或已有 `.zshrc` 时，会将 PATH 和 `eval "$(lsm init zsh)"` 追加到 `~/.zshrc`。若设置了 `ZDOTDIR`，则使用 `$ZDOTDIR/.zshrc`。已有配置会保留，重复安装只写一份。需要 Tab 补全时，另运行一次 `lsm ac`（即 `lsm add-completions`）。打开新的 zsh 终端，输入 `lsm up` 后按 Tab，即可补全为 `lsm update`。
- 自动化环境可设置 `LSM_NONINTERACTIVE=1` 跳过提问。`LSM_HOME` 可直接指定数据目录，优先于保存在用户目录 `.lsm-home.json` 的选择。
- macOS 和 Linux 需要 `curl`、`tar`、`awk`，以及 `sha256sum` 或 `shasum`。Linux 要求 glibc 2.28 或更高版本。支持 Bash、zsh 和 Fish。
- Windows 请在 PowerShell 中运行，使用的终端需要允许执行可信的本地脚本。安装器会更新用户 PATH，并将初始化命令写入当前 PowerShell 的 `$PROFILE`。
- [Unix 脚本](install.sh)和 [PowerShell 脚本](install.ps1)先读取[最新校验清单](https://github.com/fidelee/language-sum-manager/releases/latest/download/SHA256SUMS)，再按清单中的版本号下载对应安装包。若不希望直接执行在线脚本，可选择[手动安装](#手动安装)。
- 在源码根目录也可运行 `sh install.sh` 或 `.\install.ps1`。自定义路径可用 `sh install.sh --setup bash --bin-dir "$HOME/bin"` 或 `.\install.ps1 -BinDir "$HOME\bin"`。

</details>

## 工具安装目录

**从 v0.2.5 开始，新安装的工具直接放在版本目录下**，路径为 `installed/<工具>/<版本>/`。以普通 JDK 压缩包为例，lsm 会去掉多余的外层目录，在 IDEA 中可以直接选择 `installed/jdk/21.0.13.1+5/` 作为 JDK 主目录。

```text
~/.lsm/
├── installed/
│   └── jdk/
│       └── 21.0.13.1+5/
│           ├── .installed.json
│           ├── bin/
│           └── lib/
├── plugins/      # 自定义插件定义
├── cache/        # 版本索引和下载缓存
└── active.json   # 用户默认版本
```

**v0.2.4 及更早版本安装的工具可以继续使用。** 升级后，lsm 会按安装记录读取原有的 `payload/`，可以直接切换新旧版本，无需移动文件或重装。macOS 应用包等需要保留内部结构的工具，请用 `lsm env --json` 查看实际路径。详见[旧版兼容和目录说明](docs/usage.md#存储与扩展)。

## 交互选版

直接运行 `lsm`。以安装 Node.js 22.14.0 为例，依次输入 `node`、`Enter`、`s`，再输入 `22.14.0`、`Enter`、`i`。看到 `selected node@22.14.0` 后，运行 `lsm exec -- node -v` 验证。

![左侧工具表按 s 查询版本，右侧选中版本按 i 安装。下载进度显示已下载量、总量和取消键](docs/images/interactive.png)

| 当前位置 | 按键和效果 |
| --- | --- |
| 搜索框 | `Enter` 按第一列前缀搜索并进入列表，`Tab` 直接进入列表 |
| 工具表 | `s` 查可用版本，`l` 查本地版本，`w` 只看已安装，`o` 打开官网 |
| 远端版本表 | `i` 安装为用户默认，`l` 锁定到项目，`s` 临时会话，`R` 或 `F5` 刷新 |
| 本地版本表 | `u` 切换用户默认，`l` 锁定到项目，`s` 临时会话 |
| 工具表或本地表 | `c` 清缓存，`r` 请求卸载。工具表影响该工具全部版本，本地表只影响所选版本。**按 `y` 才卸载** |
| 列表通用 | `↑` / `↓` 或 `k` / `j` 移动，`g` / `G` 跳首末行，`Enter` 或 `Tab` 回到搜索框，版本表按 `b` 返回，`Esc` 退出 |

回车不会安装。空格用于向下翻页，右方向键不会查询版本。下载工具时按 `q` 可以取消。重定向和自动化任务保留纯文本。完整按键见[使用手册](docs/usage.md#第一次使用)。

**切换已安装的版本**　运行 `lsm l jdk`，用 `↑` / `↓` 或 `k` / `j` 选中版本，直接按 `i` 设为用户默认，或按 `l` 锁定到当前项目。两种操作都无需联网。`<current>` 标明当前生效的版本。已有项目锁或临时会话时，修改用户默认不会覆盖它们。

也可以运行 `lsm l`，输入 `jdk` 后按 `Enter`，再按 `l` 进入版本列表。按 `b` 返回工具表。只查当前版本用 `lsm l jdk -c`，查看所有已安装版本用 `lsm list`。

**安装进度**　上面的一键安装脚本在终端显示墨绿色进度条。交互菜单、`lsm install`、`lsm use` 和 `lsm import` 也采用这一配色。已知总量时显示下载量和百分比，解压缓存时显示安装状态。设置 `NO_COLOR=1` 可使用纯字符进度条。

## 手动安装

打开 [GitHub Releases](https://github.com/fidelee/language-sum-manager/releases/latest)，按系统和架构选择文件。Windows ARM 设备和 Apple Silicon 选 ARM64，64 位 Intel、AMD 设备选 x64。下表是 `v0.2.6` 的固定下载链接。

| 系统 | x64 | ARM64 | 解压后进入安装包目录运行 |
| --- | --- | --- | --- |
| macOS | [Intel · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-x86_64-apple-darwin.tar.gz) | [Apple Silicon · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-aarch64-apple-darwin.tar.gz) | `sh install.sh --setup zsh` |
| Linux | [x64 · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-x86_64-unknown-linux-gnu.tar.gz) | [ARM64 · tar.gz](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-aarch64-unknown-linux-gnu.tar.gz) | `sh install.sh --setup bash` |
| Windows | [x64 · ZIP](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-x86_64-pc-windows-gnullvm.zip) | [ARM64 · ZIP](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/lsm-0.2.6-aarch64-pc-windows-gnullvm.zip) | `.\install.ps1 -Setup` |

解压前比对[六份压缩包的 SHA-256](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/SHA256SUMS)。macOS 用 `shasum -a 256 文件名`，Linux 用 `sha256sum 文件名`，PowerShell 用 `Get-FileHash 文件名 -Algorithm SHA256`。请通过可信渠道核对摘要。macOS 包未经 Apple 公证，Windows 包未做代码签名。

**从旧版升级**　请使用[升级命令](#怎样从旧版升级)。重新打开终端后运行 `lsm --version`，本版应显示 `lsm 0.2.6`。各版本的实测环境、结果和限制见[安装验证记录](docs/verification.md#一键安装实测)。

**手动升级**　解压 `v0.2.6` 后，在表中对应的安装命令末尾添加 `--force`（macOS / Linux）或 `-Force`（Windows）。如果旧版装在自定义位置，请同时指定原安装目录。

### Wine 兼容安装

#### 使用 Windows ARM64 PowerShell

ARM64 版 PowerShell 在 Wine 中偶尔会在启动时或安装过程中退出。下方命令在启动 PowerShell 时设置进程参数，并使用[在线安装脚本](install.ps1)分块下载最新的 Windows 安装包。

从 **Linux 终端**运行以下命令。示例使用 Wine 12.0-rc3，Windows ARM64 版 PowerShell 7 解压在 `C:\pwsh`。请按实际位置替换 `C:\pwsh\pwsh.exe`。使用自定义 `WINEPREFIX` 时，先导出该变量，安装、升级和验证都用同一个环境。

**首次安装或重装同一版本**

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -NoProfile -Command 'irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1 | iex'
```

**从旧版升级**　普通安装会保留已有的不同版本。确认要替换时，运行带 `-Force` 的命令。

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -NoProfile -Command '& ([scriptblock]::Create((irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1))) -Force'
```

**验证**　看到 `Installed` 后，用新进程加载用户配置。升级到 `v0.2.6` 后应显示 `lsm 0.2.6`。

```sh
DOTNET_GCgen0size=0x8000000 wine 'C:\pwsh\pwsh.exe' -Command 'lsm --version'
```

`DOTNET_GCgen0size` 只对这次启动生效，用于减少 PowerShell 启动时的垃圾回收。它需要在启动前设置。`-NoProfile` 让安装过程跳过旧的启动配置，验证时再加载它。详见[安装与升级实测](docs/verification.md#一键安装实测)。

#### 不使用 PowerShell

若未安装 PowerShell，或 Wine 报证书链错误、出现 `0x80131506`、以 `139` 或 `232` 退出，可使用下面的命令。它使用宿主系统的 HTTPS 和解压工具，在当前 Wine 环境中安装 Windows 版 `lsm.exe`。如果需要 Linux 版 lsm，请用[普通安装命令](#一键安装)。

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --wine
```

需要 `wine` 或 `wine64`、`unzip`、`awk` 和一个校验工具（`sha256sum` 或 `shasum`）。在线安装还需 `curl`。使用自定义 Wine 环境时，先导出对应的 `WINEPREFIX`。安装前会检查 ZIP 和可执行文件的 SHA-256，并通过 Wine 试运行新版本。

**运行**时用 `wine` 加 `Installed` 显示的完整路径，例如 `wine "/home/lsm/prefix/drive_c/users/lsm/.local/bin/lsm.exe" --version`。此模式安装到 Wine 用户的 `%USERPROFILE%\.local\bin\lsm.exe`，不会修改 PATH 或 PowerShell 配置。

**升级**时确认要替换原来的程序，再加 `--force`。

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --wine --force
```

**离线安装**时，提前将[仓库根目录的 install.sh](https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh)、[同一正式版](https://github.com/fidelee/language-sum-manager/releases/latest)的 `SHA256SUMS` 和对应的 Windows ZIP 原样放入同一目录。核对来源后进入该目录执行以下命令，无需解压。替换已有版本时在末尾加 `--force`。

```sh
sh install.sh --wine --offline .
```

## v0.2.6 更新

- **大文件下载**。Flutter 等安装包在传输中断后，如果服务器支持分段请求、提供总长度和强 ETag，lsm 会在本次安装中从断点继续。多线程下载会先重试中断的分片。服务器忽略续传请求时会重新下载，分片标识或范围不匹配时会拒绝拼接。退出程序后不会保留未完成的文件。
- **Rust 1.95 兼容性**。锁定相互兼容的 Rattler 依赖，源码构建请使用 `cargo build --release --locked`。Rust 1.95.0 和 1.101.0 均通过 48 项单元测试。
- **JDK 选版**。可以使用 `lsm install jdk@21` 选择主版本，详见[安装和切换 JDK](#安装和切换-jdk)。

2027-01-02 在 macOS ARM64 上完成了 [83 项下载检查](docs/downloads-v0.2.6.json)。每项选取一个版本和一个目标平台，共 77 个 macOS ARM64、4 个 Windows x64 和 2 个 Linux x64 安装包。其中 71 项通过发布方摘要校验，另外 12 项记录了本地计算的 SHA-256。测试覆盖主文件下载，未逐项安装全部依赖或验证所有平台。

Flutter 3.50.4 在默认单线程下完成下载、校验和安装，8 线程下载也通过官方 SHA-256 校验。可用以下命令复测安装。

```sh
lsm install flutter@3.50.4 --require-checksum
lsm exec -- flutter --version
```

在源码目录执行 `python3 tests/check_downloads.py flutter --threads 8` 可单独复测下载。省略工具名会检查整个目录，流量约 6 GB，实际用量取决于版本和重试次数。

**[v0.2.6 发布后实测](docs/verification.md#v026-一键安装与升级)**　macOS、Linux 和 Windows 的 x64、ARM64 均通过一键首装、从 v0.2.5 执行 `lsm update` 和脚本覆盖升级。Windows 两个安装包已改为静态链接 libunwind。若之前下载的 v0.2.6 无法启动，请重新下载对应的 ZIP，或用[脚本覆盖安装](#怎样从旧版升级)。

### v0.2.5 更新

从 v0.2.4 升级到 v0.2.5 时，原有安装和项目锁可继续使用。

- 新安装的工具省去 `payload/` 和压缩包里多余的外层目录。保留 `bin/`、`lib/`、macOS 应用包等必需结构。
- 原有工具留在原位。新旧目录可以共存，已有的版本选择、项目锁和导出清单仍可使用。
- `plugins/` 继续存放自定义插件定义。若还要运行 v0.2.4 或更早的 lsm，请为旧程序指定单独的 `LSM_HOME`。
- 一键安装脚本给安装包下载预留了 60 分钟，减少慢速网络下的超时。校验清单的下载时限仍为 5 分钟，解压前会核对 SHA-256。

详见[工具安装目录](#工具安装目录)和[脚本覆盖升级](#怎样从旧版升级)。

**[v0.2.5 发布后实测](docs/verification.md#v025-一键安装与升级)**　六个平台的一键首装、从 v0.2.4 执行 `lsm update` 及脚本覆盖升级均通过。macOS ARM64 使用原生环境，macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine，未在原生 Windows 上测试。

### v0.2.4 更新

从 v0.2.3 升级可先运行 `lsm update --check`，再执行 `lsm update`。重新打开终端，用 `lsm --version` 确认显示 `lsm 0.2.4`。使用安装脚本升级时请加[覆盖参数](#怎样从旧版升级)。

- **离线切换**　在主菜单选中工具后按 `l`，用 `u`、`l`、`s` 选择用户默认、项目或临时会话版本。即使本地版本名为 `latest` 也可离线切换。如果其他终端已删除该版本，会提示错误并保留原选择。
- **项目锁检查**　`lsm cdhook`、`lsm use -E` 和环境加载会拒绝空安装或其他平台的记录。用 `lsm doctor` 定位问题，按[项目锁恢复说明](docs/usage.md#固定项目版本)修复。
- **下载重试**　接收文件时连接中断，最多自动重试两次。每次从头下载并重新计算校验值。校验失败不会启用新版本。

**[v0.2.4 发布后实测](docs/verification.md#v024-一键安装与升级)**　六个平台均已完成一键首装和从 v0.2.3 升级。部分下载中断后重试成功。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。Windows ARM64 在 Wine 下出现过异常退出，详见 [Wine 兼容安装](#wine-兼容安装)。

[v0.2.3 的 83 项插件实测](docs/plugin-switch-v0.2.3.md) · [逐项结果 JSON](docs/switch-results-v0.2.3.json)

### v0.2.3 更新

- `lsm l` 和 `lsm local` 进入本地版本表后直接聚焦列表。按 `i` 切换用户默认版本，按 `l` 写入项目锁。按 `Enter` 或 `Tab` 可返回搜索框。
- 仅选用已安装的版本。如果选中的版本刚被移除，会提示错误并保留原选择。`-c`、`--json` 和管道查询仍只读。
- 在已加载 `lsm init` 的 Bash、Zsh、Fish 和 PowerShell 中，通过本地菜单切换后会刷新当前终端的环境。

**[v0.2.3 发布后实测](docs/verification.md#v023-一键安装与升级)**　六个平台均通过一键首装和从 v0.2.2 升级。`lsm update` 和脚本覆盖升级都能保留已有配置。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。Linux x64 的同版强制重装在网络中断后重试通过。

### v0.2.2 更新

- **macOS 本地版本查询**　Finder 生成的 `.DS_Store` 文件曾让 `lsm l jdk`、`lsm list` 和清单导出报错。升级后无需删除这些文件。只剩此文件的空安装也会被识别。
- **本地版本菜单**　`lsm l` 只列出已安装的工具。选中工具后按 `l` 查看版本，`<current>` 标出正在使用的版本，全程可离线操作。
- **安装进度**　终端中的下载和解压使用墨绿色进度条，安装成功后显示「已安装」。脚本和重定向输出保持纯文本。
- **清单恢复**　修复文本清单导入失败后原有 PATH 设置发生变化，以及插件 ID 与包名不同时导出来源错误的问题。详见[复现与恢复方法](docs/plugin-switch-v0.2.1.md#清单问题与修复)。

六个离线包均附带[使用手册](docs/usage.md)、[v0.2.1 的 83 项插件实测](docs/plugin-switch-v0.2.1.md)及[逐项结果 JSON](docs/switch-results-v0.2.1.json)。

**[v0.2.2 发布后实测](docs/verification.md#v022-一键安装与升级)**　六个平台均完成一键首装和从 v0.2.1 升级，验证了 `lsm update` 和脚本覆盖安装。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。部分下载中断后重试成功，详见[下载故障处理](#无法下载或校验失败怎么办)。

### v0.2.1 更新

- **避免重复导入同一版本**　如果清单里的 `latest` 和具体版本号指向同一份安装，`lsm import` 会报告 `duplicate version`，保留原来的默认选择。请删除重复条目后重试。`--dry-run` 不联网解析 `latest`。
- **保留自定义 Pixi 插件的包名映射**　插件 ID 和 Conda 包名不同时，`lsm freeze` 会保留插件 ID。`lsm use -p` 和 `lsm use -c` 会检查实际包名，防止复用错误的安装。
- **离线资料**　六个平台的安装包均附带 [v0.1.9 的 83 项插件实测](docs/plugin-switch-v0.1.9.md)和[逐项结果 JSON](docs/switch-results-v0.1.9.json)。

**[v0.2.1 发布后实测](docs/verification.md#v021-一键安装与升级)**　六个平台均通过一键安装、同版重装和从 v0.1.9 升级。`lsm update` 和带覆盖参数的安装脚本都可升级。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。Intel 版 macOS 第一次下载中断，重新运行后通过。

### v0.1.9 更新

- **修复清单导入时选错来源的问题**　如果清单要求通过插件安装 `ninja@latest`，解析出的版本恰好已通过 Pixi 安装，lsm 会报告 `incompatible installation` 并保留原选择。来源一致时仍可复用已安装的版本。
- **离线包增加实测报告**　六个平台的压缩包都包含 [v0.1.8 的 83 项插件实测](docs/plugin-switch-v0.1.8.md)和[逐步结果 JSON](docs/switch-results-v0.1.8.json)。

**[v0.1.9 发布后实测](docs/verification.md#v019-一键安装与升级)**　六个平台均通过一键首装、同版重装和从 v0.1.8 升级。`lsm update` 和带覆盖参数的安装脚本都能升级，普通安装命令会保留旧版。macOS ARM64 使用原生环境，macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。

### v0.1.8 更新

- **导入清单前检查冲突**　清单写明具体版本号时，如果已有安装的来源或 Conda 包名不匹配，`lsm import --dry-run` 和 `lsm import` 都会在下载前提示冲突，保留原选择。
- **识别损坏的安装**　`lsm use` 和清单导入拒绝复用空目录。已安装且版本名为 `latest` 的安装器可以离线复用。
- **改善限流时的版本选择**　GitHub API 限流后，尝试从近期发布记录中找到两个不同的稳定版本，跳过指向同一文件的别名。
- **源码按模块归类**　插件、安装、网络、存储和命令行等模块有了[独立目录](#源码结构)，常用命令和快捷键保持不变。

**[v0.1.8 发布后实测](docs/verification.md#v018-一键安装与升级)**　六个平台均通过一键安装、同版重装和从 v0.1.7 升级。`lsm update` 和带覆盖参数的安装脚本均可升级。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine。两种 Windows 架构升级后均未残留旧程序或解压目录。

### v0.1.7 更新

修复 Windows 自更新后可能残留旧程序和解压文件的问题。新版先清理解压目录，待旧程序退出后再删除备份。关闭发起更新的 PowerShell 窗口也可以完成清理。

**Windows 上从 v0.1.6 升级**时，建议这一次用[带 `-Force` 的 PowerShell 安装命令](#怎样从旧版升级)，跳过旧版的清理逻辑。新版本不会扫描删除以前留下的目录。

**[v0.1.7 发布后实测](docs/verification.md#v017-安装迁移和自更新)**　六个平台均能全新安装、从 v0.1.6 升级并恢复同一份工具清单。实测安装了两个 Ninja 版本和一个 fzf 版本，重新导入后仍选中较旧的 Ninja 1.13.1。macOS x64 使用 Rosetta，Linux 使用 QEMU，Windows 使用 Wine，未在原生 Windows 上验证。

### v0.1.6 更新

- `lsm export` 保存所有已装版本和当前选择。把 `lsm-export.json` 复制到另一台机器，运行 `lsm import` 自动安装和选版。
- 新增 `lsm update`，直接从 GitHub 最新正式版更新管理器。`lsm update --check` 只检查，`--force` 可重装同版，均不会降级。
- 工具表用 `s` 查远端、`l` 查本地，菜单卸载必须按 `y` 确认。运行 `lsm --help` 可按用途查命令和简写。
- 新增安装与缓存目录选择，macOS 自动写入 zsh 初始化。下载时显示实时进度，按 `q` 可取消。
- 修复 macOS 的 V 部分旧包解压失败，以及 Wine 中 Windows 便携 Git 的初始化问题。详见[插件实测](#插件实测)。

<details>
<summary>历史版本</summary>

### v0.1.5 更新

- Windows 在线安装改为分块下载，核对文件长度和 SHA-256 后再解压。下载中断或校验失败时，保留原有程序。
- 增加 [Wine ARM64 的 PowerShell 启动方式](#wine-兼容安装)，降低安装和升级时 PowerShell 异常退出的风险。
- 继续支持 83 个插件。已安装 `v0.1.4` 的用户可以[直接升级](#怎样从旧版升级)，无需重装已有工具。

**[发布后实测](docs/verification.md#一键安装实测)**　六个平台均通过公开命令的全新安装、同版重装、旧版保护和从 `v0.1.4` 升级。macOS ARM64 使用原生环境，x64 使用 Rosetta。Linux 使用 QEMU 中的 Debian 13.8。Windows 使用 Wine，未在原生 Windows 上验证。Windows ARM64 按 [Wine 专用命令](#wine-兼容安装)独立测试两轮，均未出现 PowerShell 异常退出。

### v0.1.4 更新

- 修复 Windows ARM64 在 Wine 下安装后清理临时目录时报错的问题。PowerShell 下载脚本只解压安装所需的四个文件，并检查文件是否缺失、重复或过大。
- 增加 [Wine 兼容安装](#wine-兼容安装)，支持从 Linux 终端在线安装、离线安装和升级 Windows 版 lsm。原有 macOS、Linux 和 Windows 一键命令保持不变。
- 本版沿用 83 个插件及其版本源。已安装 `v0.1.3` 的用户可直接升级，无需先卸载或重装已有工具。

### v0.1.3 更新

- Rustup、Cygwin、MSYS2 和 Android SDK 可选更多历史版本。kubectl 只列出已发布的补丁版本。
- 修复 Windows 下部分工具选错安装包、解压时误判文件名的问题，支持 DMD 的 7z 包。Linux 下修正了 `typst-preview` 误选调试文件的问题。
- .NET 优先从微软 Blob 存储下载，增加 SHA-512 校验。详见[插件实测与修复记录](docs/plugin-switch.md#本次修复)。

</details>

## 第一次使用

重新打开终端后，运行 `lsm` 进入[交互菜单](#交互选版)。如果需要强制校验发布者的摘要，可以在项目目录外直接使用命令。

```sh
lsm --version
lsm search node --range 0,4 --json
lsm use node@22.14.0 --require-checksum
lsm exec -- node -v
```

首行显示实际安装的版本，例如 `lsm 0.2.6`。`search --json` 显示最多五个候选版本及下载地址。最后一行应输出 `v22.14.0`。以后再次选择已安装的版本，可以直接切换。

### 安装和切换 JDK

内置的 `jdk` 支持主版本号。以下命令依次安装并选用当前平台可用的 JDK 17、21、25，最后核对正在使用的 Java 和编译器版本。

```sh
lsm install jdk@17 --require-checksum
lsm install jdk@21 --require-checksum
lsm install jdk@25 --require-checksum
lsm exec -- java --version
lsm exec -- javac -version
```

主版本号匹配索引中该系列最新的稳定版。需要固定构建时，先用 `lsm search jdk --json` 查到完整版本号，再用 `lsm install jdk@21.0.13.1+5` 这样的命令安装。完整版本号只会精确匹配。

版本索引在 24 小时内直接复用。刷新时先查询 BellSoft Liberica，超时、报错或无可用结果时改查 [BellSoft 的 GitHub Releases](https://github.com/bell-sw/Liberica/releases)。备用查询只从最近 15 次发布中选择与系统、架构匹配且附有 SHA-256 的标准 JDK，不含 NIK。两个来源都失败时，lsm 会提示并尝试使用该平台的过期索引，保留原有缓存时间。离线安装还需要已缓存且能通过摘要校验的安装包。`-n` 或 `--no-cache` 会跳过缓存。

### 给项目固定版本

![终端示例，在 shop 中执行 node -v 返回 v20.19.0，离开后恢复 v22.14.0](docs/images/terminal.png)

图中展示了 macOS 下的版本选择，省略了退出子终端这一步。`shop/.lsm.lock` 只锁定这个项目的 Node.js，其他目录继续使用用户默认版本。

假设 `shop` 是已有的项目目录，下面的命令会为它选择 Node.js 20，并把版本写入 `.lsm.lock`。如果父目录已有锁文件，先用 `lsm cdhook` 确认实际使用的锁。

```sh
cd shop
lsm use -l node@20.19.0
lsm exec -- node -v
exit  # 退出 -l 打开的子终端
cd ..
lsm exec -- node -v
```

预期先看到 `v20.19.0`，再看到 `v22.14.0`。把锁文件提交到团队仓库后，其他成员可先检查内容，再运行 `lsm cdhook --install` 补装缺少的工具。

### 把工具和选中的版本带到另一台机器

在原机器上运行 `lsm export`，当前目录会生成 `lsm-export.json`。把这个文件复制到新机器，进入文件所在目录后运行 `lsm import`。例如原机器装了 Node.js 20 和 22，当前选中 20，导入后会安装两版并默认使用 20。

```sh
lsm export                    # 原机器
lsm import --dry-run          # 新机器，可先预览
lsm import                    # 补装缺项并恢复选择
lsm list                      # 查看已安装版本
```

也可指定文件名，如 `lsm export team.json` 和 `lsm import team.json`。覆盖已有清单请加 `--force`。想导出用户默认版本时，请在没有项目锁和临时会话的目录中运行。目标平台无包或校验失败时，保留原有选择。[查看清单格式和导入规则](docs/usage.md#在另一台机器恢复工具)。

### 常用命令

| 想做什么 | 命令 |
| --- | --- |
| 打开交互菜单 | `lsm` |
| 列出所有可用工具 | `lsm plugins` |
| 查看工具和对应版本 | `lsm show`、`lsm search node`、`lsm local node` |
| 列出已安装工具和版本号 | `lsm list` |
| 检查并更新 lsm 本身 | `lsm update --check`、`lsm update` |
| 设置并发下载数 | `lsm st 4` |
| 查看当前目录使用的版本 | `lsm local node -c` |
| 打开临时版本的子终端 | `lsm use -s node@20.19.0`，输入 `exit` 返回 |
| 导出已安装版本并在另一台机器恢复 | `lsm export`、`lsm import` |
| 保留旧版纯文本清单工作流 | `lsm freeze tools.txt`、`lsm use -f tools.txt` |
| 删除一个不再使用的版本 | `lsm uninstall node@20.19.0` |
| 检查环境或查看帮助 | `lsm doctor`、`lsm help use` |

[查看全部 33 个命令、简写和用法](docs/usage.md#命令和简写)。注意大小写，`lsm S` 浏览工具和官网，`lsm s jdk` 查可下载的 JDK，`lsm l jdk` 查已安装的 JDK。`lsm i` 安装管理器本身，`lsm install jdk@latest` 安装并选用 JDK。

[阅读使用手册](docs/usage.md)了解 Shell 初始化、项目锁、迁移、清理、自定义插件和 MCP。[工具速查表](docs/tools.md)按七类列出 83 个工具的安装 ID、实际命令和依赖。

## 插件实测

用 **v0.2.3 正式版** 在下列环境分别查询 83 个插件，共 249 组。**239 组有适配包，均实装了两个不同版本，完成 A → B → A 切换，导入清单后恢复原选择**。重新导出的 239 份清单均与原件逐字节一致。另有 10 组没有适配包。

| 环境 | 已查 | 无包 | 实装两版 | A → B → A | 导出和恢复 | 路径切换 | 三次启动 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| macOS ARM64 | 83 | 5 | 78 | 78 | 78 | 78 | 78 |
| Debian 13.8 x64 · QEMU | 83 | 4 | 79 | 79 | 79 | 79 | 79 |
| Windows x64 · Wine 11 | 83 | 1 | 82 | 82 | 82 | 82 | 81 |

**启动检查**　在 238 组中，三个阶段的入口均指向所选版本，命令退出码为 0 且有输出。Wine 下 `flutter.bat` 三次启动均超时，改用 SDK 自带 Dart 查询时，依次返回 3.7.12 → 3.7.11 → 3.7.12。Wine 下的 Groovy 和 WasmEdge 同时输出了额外报错。Windows 使用 Wine，未覆盖原生 Windows。

**如何复核**　[逐项版本与环境说明](docs/plugin-switch-v0.2.3.md)和[逐步结果 JSON](docs/switch-results-v0.2.3.json)列出了版本对、下载重试、启动异常和导入前卸载的版本。[v0.2.4 发布前的修复补测](docs/plugin-switch-v0.2.3.md#问题与修复)未计入表格。

[上轮 v0.2.1 实测](docs/plugin-switch-v0.2.1.md) · [v0.1.9 实测](docs/plugin-switch-v0.1.9.md) · [v0.1.8 实测](docs/plugin-switch-v0.1.8.md) · [v0.1.7 实测](docs/plugin-switch-v0.1.7.md) · [v0.1.5 实测](docs/plugin-switch-v0.1.5.md) · [历史记录](docs/plugin-switch.md)

## 常见问题

### 为什么输入 lsm 只看到一份清单？

先用 `lsm --version` 确认版本是 0.1.2 或更高。标准输入或输出被重定向，或者终端设置了 `TERM=dumb` 时，`lsm` 会像 `lsm plugins` 一样打印静态清单，便于脚本读取。请在支持交互的终端直接运行。

### 在 Wine 的 PowerShell 中，为什么把插件列表存入变量后中文乱码？

在 Wine 11 和 PowerShell 7.4.22 中，直接执行 `lsm plugins` 可正常显示中文。若控制台使用代码页 437，PowerShell 把输出读入变量时可能按错误的编码解码。在当前终端切换为 UTF-8 后，重新读取列表即可。

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$plugins = lsm plugins
$plugins
```

### 怎样从旧版升级？

先运行 `lsm --version`。**已安装 v0.2.4** 或其他支持自更新的版本时，运行以下命令即可从 GitHub 下载并更新当前的 lsm。

```sh
lsm update
```

程序按当前运行版本的系统和架构选择安装包，先核对包和程序两层 SHA-256，再运行新版 `--version`。版本和目标匹配后才替换。更新保留工具、缓存和项目锁。使用 `lsm update --check` 可仅比较版本，`lsm update --force` 可重新安装同一版本。

**从 v0.1.5 或更早版本升级**请使用下方命令。旧版没有 `update` 子命令。**Windows v0.1.6** 也建议使用下方 PowerShell 命令，避免旧版 `update` 在安装目录留下临时文件。普通安装会保留已有的不同版本，确认替换时再加覆盖参数。如果安装器询问数据目录，回车即可沿用当前目录。

**macOS / Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.sh | sh -s -- --force
```

**Windows · PowerShell**　使用 Wine ARM64 时，请改用 [Wine 升级命令](#wine-兼容安装)。

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/fidelee/language-sum-manager/main/install.ps1))) -Force
```

也可先下载并检查[安装脚本](install.sh)或 [PowerShell 脚本](install.ps1)，在脚本所在目录运行 `sh install.sh --force` 或 `.\install.ps1 -Force`。升级后重新打开终端，执行 `lsm --version` 和 `lsm plugins`。本版应显示 `lsm 0.2.6`，插件列表末行应显示 `83 plugins`。

### 安装后找不到 lsm，或者 node 还是旧版本？

先确认程序本身可以启动，再检查当前终端是否加载了初始化配置。

| 终端 | 直接检查默认安装位置 | 检查初始化 |
| --- | --- | --- |
| macOS zsh | `"$HOME/.local/bin/lsm" --version` | `whence -w lsm` 应显示 `lsm: function`。可运行 `source "${ZDOTDIR:-$HOME}/.zshrc"` |
| Linux Bash | `"$HOME/.local/bin/lsm" --version` | `type -t lsm` 应显示 `function`。若登录终端未加载 `~/.bashrc`，可在当前 Bash 中运行 `source ~/.bashrc` |
| Windows PowerShell | `& "$HOME\.local\bin\lsm.exe" --version` | `(Get-Command lsm).CommandType` 应为 `Function`。若只显示 `Application`，检查当前终端加载的 `$PROFILE` 是否与安装时写入的文件一致 |

如果 `lsm` 能运行但 `node` 版本不对，比较 `lsm local node -c` 和 `lsm exec -- node -v`。如果两者符合预期而 `node -v` 不同，按[终端初始化说明](docs/usage.md#让终端识别所选版本)检查 Shell 集成和 PATH 顺序。

### 无法下载或校验失败怎么办？

如果看到 `curl: (18)`、`curl: (56)`、`unexpected EOF` 或 `peer closed connection`，下载可能中途断开。首次安装未完成时，网络恢复后重新运行[一键安装命令](#一键安装)。升级中断时，先用 `lsm --version` 查看已有版本。仍是旧版时，重新运行 `lsm update` 或原来的[脚本升级命令](#怎样从旧版升级)。

确认能访问 [GitHub Releases](https://github.com/fidelee/language-sum-manager/releases) 和脚本所在的 `raw.githubusercontent.com`。校验失败时请停止安装，重新下载相同版本的安装包与 `SHA256SUMS`。如果网络限制访问，可以在其他设备下载并核对后进行[离线安装](#手动安装)。

在 Bash 自动化脚本中，先执行 `set -o pipefail` 再运行一键安装命令，并检查管道退出状态。否则，首次下载脚本失败时，收到空输入的 `sh` 仍可能返回成功。

### 所有工具都支持六个平台吗？

每个插件依赖上游为相应系统和架构提供发行包。可用 `lsm search node --target linux-arm64` 先查目标平台。Cygwin 和 MSYS2 提供官方安装器。部分工具需要 Java、.NET 等额外运行时。见[三平台实测版本](docs/plugin-switch-v0.2.3.md)和[逐项查询与恢复记录](docs/switch-results-v0.2.3.json)。

## 源码结构

[程序入口](src/main.rs)只负责加载模块和启动命令行。以 `lsm use node@22.14.0` 为例，命令行解析参数，插件模块查询版本，安装模块下载并展开文件，存储模块记录选择，环境模块生成对应的 PATH。

| 目录 | 职责 | 常用入口 |
| --- | --- | --- |
| [cli](src/cli) | 命令、帮助、分发和 MCP | [参数与别名](src/cli/args.rs) · [执行逻辑](src/cli/dispatch.rs) |
| [plugins](src/plugins) | 插件定义、上游版本查询和平台匹配 | [83 项定义](src/plugins/tools.json) · [注册与缓存](src/plugins/registry.rs) |
| [installer](src/installer) | 安装、校验、解压、Conda 和工具初始化 | [安装流程](src/installer/install.rs) · [目录布局](src/installer/layout.rs) |
| [network](src/network) | HTTP 请求、并行下载、代理和镜像 | [客户端](src/network/client.rs) · [网络配置](src/network/config.rs) |
| [storage](src/storage) | 本地安装记录、默认选择、锁和清单迁移 | [数据目录](src/storage/state.rs) · [清单读写](src/storage/inventory.rs) |
| [environment](src/environment) | 切换 PATH、Shell 初始化和启动文件 | [环境生成](src/environment/shell.rs) · [启动配置](src/environment/profile.rs) |
| [manager](src/manager) | 诊断、迁移和 lsm 自更新 | [诊断与迁移](src/manager/admin.rs) · [自更新](src/manager/update.rs) |
| [tui](src/tui) | 交互选择、按键、渲染和下载进度 | [选择器](src/tui/mod.rs) · [进度条](src/tui/progress.rs) |

模块内部测试与源码放在一起。[跨模块测试](src/tests)按插件目录、发行包来源和安装行为分类。[命令行与实装测试](tests)和[安装、打包脚本](scripts)仍在项目根目录下。

## 验证和打包

本项目用 Rust 实现。源码构建需要 Rust 1.95 以上、C/C++ 编译工具和 CMake。macOS 需要 Xcode Command Line Tools，Linux 需要常规编译工具和 liblzma 开发头文件，Windows 源码安装默认使用 MSVC。

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

使用 `sh scripts/install.sh --setup zsh`、`sh scripts/install.sh --setup bash` 或 `.\scripts\install.ps1 -Setup` 从源码安装。在项目根目录运行 `python3 scripts/package.py` 生成源码包。生成二进制包时需要指定目标和已编译的文件，例如 `python3 scripts/package.py --target aarch64-apple-darwin --bin target/release/lsm`。

<details>
<summary><strong>运行回归和实装测试</strong></summary>

```sh
cargo build --locked
python3 -B tests/cli.py
python3 -B tests/tui.py
python3 -B tests/download_test.py
python3 -B -m unittest discover -s tests -p install_progress.py
python3 -B tests/install_home.py
python3 -B tests/package_test.py
python3 -B tests/release_test.py
```

用 `LSM_BIN` 指定自定义构建路径。Windows x64 和 ARM64 可在 PowerShell 运行 `.\tests\install_release_windows.ps1` 验证下载逻辑，用 `.\tests\install_windows.ps1 -Bundle <已解压的安装包目录>` 验证本机架构的离线安装和文件完整性。`tests/install_matrix.py` 会联网下载并执行上游程序，建议在独立测试环境中运行。示例及参数见 `python3 tests/install_matrix.py --help`。

Windows 发布后可运行 `.\tests\windows\update.ps1 -Exe .\lsm.exe`，测试会复制一份 lsm 到临时目录，联网重装最新正式版，检查程序版本以及更新文件是否清理完毕。

实测一对版本时，在 `--only` 后写 `插件ID@版本A,版本B`。下面的命令会在临时目录内依次选用 Node.js 22、20、22。每一步都检查当前选择、安装清单、可执行文件路径和实际运行结果。退出时移除临时目录，保留三条 JSONL 记录。

```sh
cargo build --locked
python3 tests/install_matrix.py small --bin target/debug/lsm --only node@22.14.0,20.19.0 --output node-cycle.jsonl
```

增加 `--inventory` 可从空目录导入两个版本，切换后导出，再改选第二版、预览并恢复原选择。脚本会核对再次导出的清单与原文件逐字节相同，成功时最后一条记录含 `"inventory_restored": true`。

```sh
python3 tests/install_matrix.py small --bin target/debug/lsm --only ninja@1.13.2,1.13.1 --inventory --output ninja-cycle.jsonl
```

Windows 使用 `python` 或 `py -3`，将二进制路径改为 `target\debug\lsm.exe`。输出文件按次追加。

</details>

### 发布新版本

GitHub Release 使用 `vX.Y.Z` 标签。上传六个目标的安装包和名为 `SHA256SUMS` 的校验文件，每个平台只保留本次版本的记录。将该版本发布为最新正式版后，首页安装命令会自动选用它。跨平台构建流程可参考[工作流示例](docs/workflows/native.yml)。

## 致谢

命令行为参考 [VMR v0.8.7](https://github.com/gvcgo/version-manager/tree/v0.8.7)。本项目采用独立的 Rust 实现，内置[工具定义](src/plugins/tools.json)。预编译包的依赖说明见包内 `THIRD_PARTY.txt` 和 `notices/`。
