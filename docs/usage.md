# lsm 使用手册

[安装与下载](../README.md) · [83 项工具速查](tools.md) · [测试范围](verification.md)

本手册以 lsm v0.2.4 为基础，同时标注了 `main` 分支的[安装目录变化](#存储与扩展)。

## 第一次使用

在项目目录外运行 `lsm`。想把 Node.js 22.14.0 设为默认版本，可以依次输入以下内容。

1. 输入 `node`，按 `Enter` 搜索，按 `s` 查看本机可用的版本。
2. 输入 `22.14`，按 `Enter` 筛选。也可以按 `Tab` 浏览全部结果。用上下键选择 `22.14.0`。
3. 按 `i` 安装或切换。看到 `selected node@22.14.0` 后，运行 `lsm exec -- node -v` 查看实际启动的版本。

![搜索、选择版本和下载进度](images/interactive.png)

主菜单 `lsm` 的各页默认聚焦搜索框。输入框中的字母只用于搜索。按 `Enter` 会按第一列做区分大小写的前缀匹配并聚焦表格，`Tab` 切到表格时不执行新搜索。表格中按 `Enter` 或 `Tab` 回到搜索框。

| 当前页面 | 按键 | 操作 |
| --- | --- | --- |
| 工具表 | `s` / `l` | 查询远端版本 / 查看本地版本 |
| 工具表 | `w` / `o` | 切换已安装工具与全部工具 / 打开工具官网 |
| 工具表 | `c` / `r` | 清理该工具的下载缓存和版本列表 / 请求卸载这个工具的所有版本 |
| 远端版本表 | `i` / `l` / `s` | 安装并设为用户默认 / 写入项目锁 / 仅在临时会话使用 |
| 远端版本表 | `R` 或 `F5` | 忽略缓存重新查询 |
| 本地版本表 | `u` / `l` / `s` | 切换用户默认 / 写入项目锁 / 仅在临时会话使用 |
| 本地版本表 | `c` / `r` | 清理所选版本的下载缓存 / 请求卸载所选版本 |
| 两个版本表 | `b` 或 `←` | 返回工具表并保留搜索和位置 |
| 任一表格 | `↑` / `k`、`↓` / `j` | 上下移动，搜索框中可用方向键进入表格 |
| 任一表格 | `g` / `Home`、`G` / `End` | 跳到首行或末行 |
| 任一表格 | `PgUp` / `PgDn`、`Ctrl+U` / `Ctrl+D` | 上下翻整页或半页。`f` 和空格向下翻页，`b`、`u`、`d` 未被页面占用时分别上翻整页、上翻半页、下翻半页 |
| 任意焦点 | `Esc` / `Ctrl+C` | 退出菜单 |

**菜单卸载需确认。** `r` 会显示工具名和版本或 `@all`。只有小写 `y` 会执行卸载，其他键取消。清缓存保留已安装的程序和共享 Conda 依赖。

**本地版本切换**　在 v0.2.4 中，主菜单按 `l` 可打开本地版本表。使用 `u`、`l`、`s` 时只选用列表中的本地版本，即使版本名是 `latest` 也不会查询远端。如果另一个终端刚删除了所选版本，请重新打开列表。要下载新版本，使用远端版本表或 `lsm use`。

**下载时可以按 `q` 或 `Ctrl+C` 取消。** 进度条按已接收字节刷新。服务器未提供总大小时显示移动的色块和已下载量。窄窗口会缩短文件名，设置 `NO_COLOR=1` 可关闭配色。脚本可以设置 `LSM_NONINTERACTIVE=1` 禁用交互，重定向时没有动态进度条。

**下载中断**　从 v0.2.4 开始，接收文件时连接中断会自动重试，最多两次。每次从头下载，重置进度并重新计算校验值。遇到校验不符或磁盘写入失败时，请先排查来源或剩余空间。

**安装进度**　在线安装脚本在终端显示管理器的下载进度。交互菜单、`lsm install`、`lsm use` 和 `lsm import` 也使用墨绿色进度条。下载到 100% 后还需要校验和解压。从缓存解压时也显示安装状态，写入成功后显示「已安装」。已安装的版本可以直接复用。`q` 仅用于取消 lsm 内置下载。

## 命令和简写

直接运行 `lsm` 打开菜单。下面列出 33 个公开子命令，简写区分大小写，也要加 `lsm` 前缀。用 `lsm --help` 看分组说明，用 `lsm help use` 或 `lsm use --help` 看某一条的参数。

| 命令 | 简写、兼容命令或常用选项 | 作用 |
| --- | --- | --- |
| `lsm show` | `S` | 浏览工具和官网，可用 `o` 打开官网 |
| `lsm search node` | `s` | 浏览本机可用的版本与安装方式。单独运行 `lsm s` 打印插件清单 |
| `lsm local [工具]` | `l` | `lsm l jdk` 查看和切换本地 JDK，`<current>` 表示当前生效。`lsm l jdk -c` 只输出版本号，`lsm l -c` 汇总各工具的生效版本 |
| `lsm installed-sdks` | `in` | 每行一个已安装工具 ID |
| `lsm installed-info` | `list`、`ii` | 按工具汇总已安装版本 |
| `lsm use node@22.14.0` | `u`、`h`、`install` | 下载或复用指定版本并切换。写 `@latest` 选择最新候选 |
| `lsm uninstall node@22.14.0` | `remove`、`uni`、`r` | 直接卸载。`node@all` 删除全部受管 Node.js 版本，命令行无确认 |
| `lsm setup miniconda` | — | 执行已选工具的初始化步骤，支持 Miniconda、Git for Windows 和 MoonBit |
| `lsm exec -- node -v` | — | 用当前生效的环境执行程序，适合未加载 Shell 集成的场景 |
| `lsm cdhook` | — | 检查项目锁和缺失版本，加 `--install` 补装 |
| `lsm session` | `se` | 用 JSON 列出临时会话中的版本，未启用时显示 `inactive` |
| `lsm is-session-mode` | `session-mode`、`ism` | 查询当前状态，显示 `global mode` 或 `session mode` |
| `lsm nested-sessions` | `ns`、`nested` | 切换允许嵌套会话的开关 |
| `lsm set-proxy http://127.0.0.1:7890` | `sp` | 保存正向代理。`lsm sp off` 关闭 |
| `lsm set-reverse-proxy https://proxy.example.org/` | `sr`、`srp` | 设置反向代理前缀。`lsm sr off` 关闭 |
| `lsm set-download-threads 4` | `st`、`sdt` | 设置下载并发数，默认 1，最多 16，0 按 1 处理 |
| `lsm toggle-customed-mirrors` | `tm`、`tcm` | 启用或停用自定义镜像 |
| `lsm version` | `v` | 输出版本和构建提交。`lsm --version` 只显示程序名和版本 |
| `lsm install-self` | `i`、`is` | 将当前 lsm 安装到用户目录并配置终端 |
| `lsm add-completions` | `ac` | 自动识别 Shell 配置文件并写入命令补全，重开终端生效。macOS 已有 `.zshrc` 时优先写入该文件 |
| `lsm completion zsh` | — | 只输出指定 Shell 的补全脚本 |
| `lsm init zsh` | — | 输出 Shell 初始化脚本，加载方法见下文 |
| `lsm env --json` | — | 查看 lsm 生成的环境变量和 PATH，也可指定 Shell 输出设置命令 |
| `lsm plugins` | — | 列出内置与自定义插件，`--json` 输出结构化清单，`-u` 清除版本索引缓存 |
| `lsm template github` | — | 生成自定义插件模板，可用 `--dir` 指定目录 |
| `lsm doctor` | — | 检查安装目录、环境和 PATH，支持 `--json`、`--strict` |
| `lsm mcp` | — | 通过标准输入输出提供 MCP 服务，默认只读 |
| `lsm uninstall-self` | `Uins` | 删除匹配的管理器、受管版本和下载缓存，清理启动块。保留工具和缓存请加 `--keep-data` |
| `lsm update` | `--check`、`--force` | 更新管理器，参数分别用于只检查、重装同一版本 |
| `lsm export [文件]` | `--force` | 保存全部已安装版本和生效选择，默认文件为 `lsm-export.json` |
| `lsm import [文件]` | `--dry-run`、`--require-checksum` | 预览或自动安装并选版，可要求发布者提供校验摘要 |
| `lsm freeze tools.txt` | `fz` | 导出纯文本清单，使用 `lsm use -f tools.txt` 恢复 |
| `lsm migrate --system` | `--asdf`、`--vfox`、`--system` | 检查其他版本管理器或系统工具并生成恢复清单，至少选择一种来源 |

`lsm i` 安装的是管理器本身，`lsm install 工具@版本` 安装或选择工具。`lsm -h` 显示帮助，`lsm h` 是 `use` 的别名。`lsm -V` 和 `lsm --version` 显示简短版本。安装脚本另有内部入口 `lsm __setup-home`，用于选择数据目录。

`-c` 的作用取决于子命令。`lsm search python -c` 从 conda-forge 查询同名包，`lsm use python@3.11.9 -c` 从该来源安装并由用户管理 PATH，`lsm local python -c` 只输出当前生效的版本号。

### 查看本地版本

运行 `lsm l jdk` 或 `lsm local jdk`，光标直接落在已安装的 JDK 版本列表。也可以运行 `lsm l`，输入 `jdk` 后按 `Enter`，再按 `l` 打开版本列表。

| 在本地版本列表按键 | 效果 |
| --- | --- |
| `↑` / `↓` 或 `k` / `j` | 移动到要使用的版本 |
| `i` | 将高亮版本设为用户默认，保留项目锁 |
| `l` | 将高亮版本写入项目的 `.lsm.lock`，保留用户默认 |
| `Enter` / `Tab` | 返回搜索框。输入 `27` 再按 `Enter` 筛选版本 |
| `b` / `←` | 从工具表进入时，返回工具表并保留位置 |
| `Esc` | 退出 |

`<current>` 代表实际生效的版本。临时会话和项目锁优先于用户默认。升级后请重新打开终端，加载新的 `lsm init` 函数。可用 `lsm l jdk -c` 核对当前版本，用 `lsm list` 查看全部安装记录。

此菜单只使用本地已有版本。若操作前该版本已被移除，会提示错误并保留原选择。管道中的 `lsm l` 仍每行输出一个已安装工具名，`lsm local --json` 保留完整安装记录。需要安装或卸载时，运行 `lsm`。

JDK 版本尾部的 `+数字` 是[构建号](https://docs.oracle.com/en/java/javase/24/docs/api/java.base/java/lang/Runtime.Version.html)。例如 `27.0.1+11` 是 JDK 27.0.1 的第 11 号构建，它比 `27+36` 更新。安装时保留完整版本号。

macOS 遇到 `unsafe name or version: ".DS_Store"` 时，先运行 `lsm update` 升级到 v0.2.2 或更高版本，重新打开终端后再运行 `lsm l jdk`。无需手动删除 Finder 的文件。如果安装内容已被清空，只剩下 `.DS_Store`，请用 `lsm r 工具@版本` 移除该条记录，再用 `lsm use 工具@版本` 重新安装。

### 版本范围和会话

- `lsm use node@22.14.0 -s`（`--session-only`）在子终端中使用所选版本。输入 `exit` 返回。`-s` 和 `-l` 同时给出时，优先使用 `-s`。
- `lsm use node@22.14.0 -l`（`--lock-version`）合并写入最近的 `.lsm.lock`。交互模式下会尝试打开子终端，脚本只写锁。
- `lsm use -E`（`--enable-locked-version`）使用项目锁中**已安装**的版本打开子终端。没有锁定项时直接返回，缺少工具时先检查锁再执行 `lsm cdhook --install`。
- `lsm use python@3.11.9 -c`（`--install-by-conda`）使用 conda-forge，显示安装前缀，环境变量由用户自行设置。希望自动管理 PATH 时使用 `-p` 或 `--pixi`。

### 网络和自更新

优先使用官方源。需要自定义镜像时，在数据目录的 `network.json` 中保留已有设置并补充 `mirrors` 映射，例如 `{"mirrors":{"https://github.com":"https://mirror.example.org/github"}}`。示例域名需要换成可信服务，再用 `lsm tm` 启用。镜像按最长地址前缀匹配，不再叠加反向代理。其余适合代理的下载优先使用正向代理。支持 Range 和强 ETag 的大文件可以分段下载，首批不支持时回退到普通下载。

`lsm update --check` 比较已装版本和 [GitHub 最新正式版](https://github.com/fidelee/language-sum-manager/releases/latest)。`lsm update` 把包固定到选定版本，核对压缩包与程序的 SHA-256、平台和版本后，替换正在使用的可执行程序。更新跳过自定义镜像和反向代理。请确保安装目录可写。两份摘要都来自该发布渠道，不能替代独立的签名。`--force` 允许重装同版，不执行降级。v0.1.5 及更早版本请先用[安装脚本升级](../README.md#怎样从旧版升级)。

Windows 从 v0.1.6 升级时，建议用[带 `-Force` 的安装命令](../README.md#怎样从旧版升级)。v0.1.6 的更新程序在 Wine 下可能留下 `.lsm-update-*` 目录。从 v0.1.7 发起的更新会先清理解压文件，再单独处理仍在运行的旧程序。请保留任何恢复失败时提示的备份，直到确认新程序能正常使用。

## 直接使用命令

标准输入或输出被重定向，或 `TERM=dumb` 时，无参数的 `lsm` 与 `lsm plugins` 一样打印插件清单并退出。脚本可用以下命令查询和安装。需要强制校验发布摘要时，使用带 `--require-checksum` 的安装命令。

```sh
lsm plugins
lsm search node --range 0,4 --json
lsm use node@22.14.0 --require-checksum
lsm local node -c
lsm exec -- node --version
```

1. `plugins` 列出工具 ID、来源和名称。`search --json` 列出可下载的版本和网址，`0,4` 表示从第 0 项到第 4 项，最多五条。
2. `use` 下载并选择版本，已有相同安装时可直接切换。`--require-checksum` 要求能验证发布摘要。支持 SHA-256 和 SHA-512，缺少摘要或校验不符时停止安装。
3. `local node -c` 应打印 `22.14.0`。最后一行启动 Node.js，应打印 `v22.14.0`。两者分别回答“lsm 选中了什么版本”和“实际启动了什么程序”。

需要提供 `工具@版本`。写成 `node@latest` 会优先选择稳定版，实际候选受上游和平台影响。希望固定版本时，复制 `search` 列出的完整版本号。

## 让终端识别所选版本

macOS 检测到 zsh 或原有 `.zshrc` 时，安装器会自动向 `${ZDOTDIR:-$HOME}/.zshrc` 追加带标记的 PATH 和初始化命令，重复安装仅保留一份。重新打开终端或运行 `source "${ZDOTDIR:-$HOME}/.zshrc"`。已初始化的 zsh、Bash、Fish 可以运行 `slsm` 重载集成。只想让当前窗口生效时，选择下方对应命令。运行前请确认 `lsm` 指向可信的本机程序。

**Bash**

```bash
eval "$(lsm init bash)"
```

**zsh**

```zsh
eval "$(lsm init zsh)"
```

**Fish**

```fish
lsm init fish | source
```

**PowerShell**

```powershell
Invoke-Expression (& lsm init powershell | Out-String)
```

初始化后可以直接运行 `node --version`。`lsm init` 只输出脚本，需由当前 Shell 加载。脚本、自动化任务和未初始化的终端可始终使用 `lsm exec -- node --version`。

## 固定项目版本

进入准备管理的项目根目录。先运行 `lsm cdhook` 检查现有锁定项。`-l` 从当前目录向上寻找最近的 `.lsm.lock`，会合并写入该文件。找不到时才在当前目录新建。如果父目录已有锁，而子项目应该独立，请先在子项目根目录新建内容为 `{}` 的 `.lsm.lock`。

```sh
lsm use -l node@22.14.0 --require-checksum
exit  # 仅在打开了子终端时执行
lsm cdhook
lsm local node -c
lsm exec -- node --version
```

第一次锁定 Node.js 后，`.lsm.lock` 的内容如下。已有其他工具的记录会保留。

```json
{
  "node": "22.14.0"
}
```

把锁文件提交到项目仓库。其他成员拉取代码后，先审阅锁文件，在项目中执行 `lsm cdhook`。缺版本时会看到 `node@22.14.0 missing`。确认来源可信后运行以下命令。

```sh
lsm cdhook --install
lsm cdhook
lsm exec -- node --version
```

再次检查应显示 `node@22.14.0 installed`。进入目录不会自动下载缺项。需要严格校验时，对缺项显式运行 `lsm use -l node@22.14.0 --require-checksum`。项目锁只记录工具 ID 和版本号，未记录下载地址、平台或完整的传递依赖。

**显示已安装却无法使用**　v0.2.3 的 `cdhook` 可能把空安装目录或其他平台的记录判为已安装。v0.2.4 会在激活前检查平台和安装内容。若提示 `empty installation` 或 `wrong host`，先确认并备份需要保留的文件，再执行 `lsm r 工具@版本` 移除该版本。检查项目锁后用 `lsm cdhook --install` 补装。这会删除该版本在本机的安装文件，其他项目若引用它也会受影响。

### 同一个工具选了多个版本，哪个生效？

| 优先级 | 操作 | 影响范围 |
| --- | --- | --- |
| 1 | `lsm use -s node@22.14.0` | 新开的交互式子 Shell。输入 `exit` 返回 |
| 2 | `lsm use -l node@22.14.0` | 最近的 `.lsm.lock` 所在目录和子目录，直到遇到另一份锁 |
| 3 | `lsm use node@22.14.0` | 当前用户的默认选择，保存在数据目录下的 `active.json` |

**全局选择保存在哪里**　macOS 和 Linux 默认使用 `~/.lsm/active.json`，Windows 默认使用 `%USERPROFILE%\.lsm\active.json`。如果安装时指定了其他数据目录，查看该目录里的 `active.json`。例如选择 `~/tools/lsm` 后，版本选择在 `~/tools/lsm/active.json`，已下载的 JDK 在 `~/tools/lsm/installed/jdk/`，缓存位于 `~/tools/lsm/cache/`。`LSM_HOME` 环境变量的优先级最高。

每个工具单独应用优先级。假设项目已锁定 Node.js 22.14.0，项目外需要另一个版本。以下命令会更新用户默认版本，请按需执行。

```sh
lsm use node@20.11.0 --require-checksum
lsm local node -c
```

仍在项目内时，第二行显示 `22.14.0`。离开项目并进入没有其他锁文件的目录，再运行 `lsm local node -c` 会看到 `20.11.0`。若要让项目也跟随用户默认版本，先备份锁文件，再移除对应键，保留其他工具和合法的 JSON 结构，最后执行 `lsm cdhook`。

Bash 在显示交互提示符时检查目录变化，zsh 和 Fish 在切换目录时刷新。PowerShell 切换目录后运行 `lsm cdhook`。子 Shell 中可用 `lsm session` 查看状态，`lsm nested` 会切换是否允许嵌套会话。

## 在另一台机器恢复工具

使用 v0.2.1 时，建议先用 `lsm export backup.json` 备份，保留自定义插件定义。若用 `lsm use -f` 恢复文本清单时中途失败，请核对 `lsm env --json` 的 PATH 和原来的选择。v0.2.2 已修复失败后环境模式被改写、异名 Pixi 插件定义暂缺时导出来源错误的问题。[复现和处理方法](plugin-switch-v0.2.1.md#清单问题与修复)

### 导出和导入 JSON

在原机器上运行 `lsm export`。将生成的 `lsm-export.json` 复制到新机器，在文件所在目录运行 `lsm import`。也可以自行指定清单路径。

```sh
lsm export team.json
lsm import team.json --dry-run
lsm import team.json --require-checksum
lsm list
lsm local node -c
```

`export` 保存所有已安装版本，包括没有选中的版本。当前生效版本按会话、最近的项目锁、用户默认的顺序读取。若只想迁移日常默认设置，请先离开项目和临时会话。默认拒绝覆盖已有文件，需要替换时用 `lsm export team.json --force`。

```json
{
  "schema": 1,
  "tools": [
    {"id": "node", "version": "22.14.0", "backend": "plugin", "selected": false},
    {"id": "node", "version": "20.19.0", "backend": "plugin", "selected": true}
  ]
}
```

- `plugin` 按目标平台的插件规则安装，`pixi` 使用 conda-forge 并配置环境，`conda` 保留手动管理环境的方式。只导出版本信息，不携带下载地址、密钥、文件路径、缓存和脚本。使用自定义插件时，需要先在新机器上安装相应的可信插件定义。
- `--dry-run` 在本地检查结构、插件和已有安装，显示将安装、复用和选择的版本。预览不会联网检查远端版本。重复条目、同一工具多个选中项、非法名称、符号链接和大于 1 MiB 的文件都会被拒绝。
- 导入按本机平台下载缺项并复用已装版本，全部成功后才将 `selected: true` 的版本设为用户默认。没有指定选择的工具保留原默认，不删除其他工具和版本。项目锁与会话仍优先。需要 `lsm setup` 的工具仍需单独初始化，导入不会运行外部安装向导。
- 校验失败、版本在目标平台无包或取消下载时，已完成安装的版本保留，原默认选择不变。修正清单后可重新执行。请只导入可信来源的清单。

**已有安装的兼容性**　清单写明具体版本时，`import --dry-run` 和 `import` 会检查本机同名同版本的安装记录。平台、安装来源或 Conda 包名不匹配时，导入会在下载前停止，保留原选择。先确认要保留哪一份，再调整清单或备份并卸载冲突版本。如果安装记录还在、工具文件已清空，确认备份后用 `lsm r 工具@版本` 清理损坏的记录，再导入。

**手写清单中的 `latest`**　使用 v0.1.8 时，建议保留 `lsm export` 导出的具体版本号。把版本号改成 `latest` 后，如果解析出的版本已通过其他来源安装，v0.1.8 可能误选它。例如清单要求用插件安装 Ninja，本机却只有同一版本的 Pixi 安装。v0.1.9 已补上解析后的来源检查，发现冲突会报 `incompatible installation`，原默认选择不变。`--dry-run` 不联网解析别名，无法预判此类冲突。版本名本身就是 `latest` 的已装安装器仍可离线复用。

### 避免重复版本和包名冲突

**v0.1.9 用户**　跨机器恢复时，保留 `lsm export` 写出的具体版本号。手写清单里不要给同一工具同时列出 `latest` 和它所指向的具体版本。假如 `ninja@latest` 解析为 `1.13.2`，两条记录可能被当作两份安装，导入时改变默认选择，再次导出却只剩一条。

自定义 Pixi 插件的 ID 可以和包名不同。例如插件 `aliaslua` 映射到 conda-forge 的 `lua` 时，使用 `lsm use aliaslua@5.5.0`。`-p` 和 `-c` 会直接按 `aliaslua` 这个包名查找。若旧清单因此报告 `incompatible installation`，先备份 JSON，确认目标机器有相同的插件定义，且安装来源确为 `conda-forge/lua`，再将该条目的 `backend` 改回 `plugin`。先运行 `lsm import --dry-run`，核对预览后执行 `lsm import`。

**v0.2.1 的处理方式**　`lsm import` 在解析 `latest` 后检查重复版本，遇到冲突会报告 `duplicate version` 并保留原默认选择。`-p`、`-c` 复用安装前会核对实际包名，`lsm freeze` 保留异名插件的 ID。如果旧清单里有重复条目，请保留具体版本号并确认 `selected` 后再导入。[查看三平台复测](plugin-switch-v0.1.9.md#清单问题与修复)

### 兼容已有的文本清单

`.lsm.lock` 用来共享一个项目的版本要求。`freeze` 用来导出当前用户已安装的全部受管版本，包括同一工具的其他版本。若想导出用户默认选择，请在没有项目锁和临时会话的目录执行。

```sh
lsm freeze tools.txt
```

复制 `tools.txt` 到目标机器，检查内容和目标平台的可用版本，再执行以下命令。

```sh
lsm use -f tools.txt
lsm local -c
```

同一工具排在最后的版本会被选中。`pixi:` 表示使用 conda-forge 后端。空行和以 `#` 开头的行会跳过。导出到已有文件需加 `--force`。恢复中途失败时，原来的选择保留，已成功安装的版本也会留在本地。修正清单后可重试。

<details>
<summary><strong>从 asdf、vfox 或当前 PATH 导入</strong></summary>

```sh
lsm migrate --asdf
lsm migrate --vfox
lsm migrate --system
```

只运行所需的命令。在当前目录分别生成 `migration_from_asdf.txt`、`migration_from_vfox.txt` 或 `migration_from_system.txt`，不会直接安装。系统扫描只按文件名识别程序，写入 `@latest`。核对并补齐版本号后，可用 `lsm use -f migration_from_system.txt` 恢复。

`lsm migrate --asdf names.txt` 可读取两列空白分隔的名称映射，左侧为旧工具名，右侧为 lsm ID。内置映射已有 `nodejs node`、`golang go` 和 `java jdk`。

</details>

## 查询、清理与排错

| 想做什么 | 运行 |
| --- | --- |
| 查看所有本地版本，或查看 Node.js 的 `<current>` 标记 | `lsm list`、`lsm local node` |
| 查看生效的工具和安装来源 | `lsm local -c --json` |
| 查询其他平台的下载包 | `lsm search node --target linux-arm64 --range 0,2 --json` |
| 跳过本地版本缓存 | `lsm search node -n --range 0,9` |
| 清除所有插件的版本列表缓存 | `lsm plugins -u` |
| 从 conda-forge 查询 Python | `lsm search -p python --range 0,4` |
| 检查将传给子进程的环境 | `lsm env --json` |
| 查看故障提示 | `lsm doctor --quiet` |
| 在自动化任务里检查警告，出现警告即返回非零 | `lsm doctor --json --strict` |
| 生成 zsh 补全脚本 | `lsm completion zsh` |
| 查看子命令的完整参数 | `lsm help use` |

`--target` 只影响查询。可选 `macos`、`linux`、`windows`，分别搭配 `x64` 或 `arm64`，以短横线连接。安装时按本机选择。

**清理版本前**，用 `lsm local node` 查看现有安装，确认其他项目不再依赖该版本。`lsm uninstall node@22.14.0` 只移除这一个受管版本，`lsm uninstall node@all` 移除所有受管 Node.js 版本。卸载会取消对应的用户默认选择，项目锁仍保留。

### 为什么切换后还是老版本？

先比较 `lsm local node -c`、`lsm exec -- node --version` 和 `node --version`。如果前两项符合预期，重新加载 Shell 集成，并用 `command -v node` 或 PowerShell 的 `Get-Command node` 查看当前解析路径。若 `local node -c` 没输出，检查 `lsm cdhook` 是否报告缺项。系统上同名命令仍可能被 PATH 找到。

### 下载失败或找不到版本怎么办？

- 默认版本缓存有效期为 24 小时。用 `-n` 刷新，确认上游提供适合当前系统和 CPU 的构建。GitHub 接口限流时，会尝试近期公开发布页，旧版可直接指定完整版本号。
- 从 v0.1.8 起，若 GitHub API 被限流，lsm 会从近期发布订阅中最多检查 10 条链接，尝试找到两个不同的稳定版本。相同版本号或相同 SHA-256 的包只列一次。订阅不可用时仍会保留已找到的最新版。回退结果可能缺少旧版，待限流解除后可刷新列表。
- 摘要不匹配时不要运行下载文件。核对来源、版本与上游校验文件后重试。缺少摘要时默认会警告，严格模式会拒绝安装。
- `lsm use rustup@latest`、`lsm use cygwin@latest` 和 `lsm use msys2@latest` 提供安装器。Miniconda 和 Windows 便携 Git 还需运行 `lsm setup`。详见[各工具的启动命令与前置条件](tools.md)。

## 存储与扩展

管理器程序默认位于用户目录下的 `.local/bin`。交互安装完成后，可手动选择语言、工具与缓存的共同目录。首次回车默认使用 `~/.lsm`，已设置目录时回车沿用。可输入独立绝对路径或 `~/` 开头的路径。目录切换不会自动迁移现有数据。读取优先级依次为 `LSM_HOME`、用户目录的 `.lsm-home.json`、默认目录。设置 `LSM_HOME`、`CI`、`LSM_NONINTERACTIVE` 或没有可用的交互终端时跳过目录提问。

### 新旧安装如何共存

| 内容 | 相对于数据目录的路径 |
| --- | --- |
| `main` 分支新安装的普通压缩包 | `installed/<工具>/<版本>/bin/` 或版本目录下的可执行文件 |
| v0.2.4 及更早版本的安装 | `installed/<工具>/<版本>/payload/` 下的原始内容 |
| 每个版本的安装记录 | `installed/<工具>/<版本>/.installed.json` |
| 用户默认版本 | `active.json` |
| 自定义插件定义 | `plugins/*.json`，83 个内置插件无需放在这里 |
| 版本索引和下载缓存 | `cache/` |

新程序按每个版本的安装记录分别识别目录。新安装记录含 `"layout": "flat"`，无该字段的旧记录继续从 `payload/` 加载。切换、导入和升级管理器都不会自动重排已有目录。旧版项目锁和清单仍可使用。导入到空数据目录时，新下载的工具采用新布局。

普通归档只有一层多余的包装目录时，会在安装前移除该层。软件自带的 `bin`、`Scripts`、macOS 应用包和相对链接所依赖的外层目录会保留。Pixi 和 Conda 使用固定环境前缀。运行 `lsm env --json` 可查看当前生效的 `JAVA_HOME`、`MAVEN_HOME` 和 `PATH`。在 macOS 上选择带 `Contents/Home` 的 JDK 时，请使用实际的 `JAVA_HOME`。

**不要手动移动 `payload` 或修改安装记录。** v0.2.4 及更早的程序只能识别旧布局。需要同时运行两个管理器版本时，请为旧程序指定单独的 `LSM_HOME`。在另一台机器恢复自定义插件时，还要复制可信的插件定义。

<details>
<summary><strong>添加自定义插件与对接 MCP</strong></summary>

`lsm template json -d ./examples` 会生成 `examples/json.json`。修改 `id`、`name`、`source` 后，将文件放入数据目录的 `plugins` 子目录。ID 需小写且不能与内置工具冲突。模板还支持 `github`、`html`、`static` 和 `pixi`。

`json` 类型的 `source` 应指向可信的 HTTPS 版本列表。列表中的下载包需要匹配当前系统和 CPU。请发布每个文件的真实 `sha256`（64 位十六进制）或 `sha512`（128 位十六进制）。若同时提供两者，两项都必须匹配。返回格式示意如下。

```json
[
  {
    "version": "1.0.0",
    "url": "https://example.org/releases/demo-1.0.0.tar.gz"
  }
]
```

`lsm mcp` 通过标准输入输出提供插件列表、版本查询、安装列表、环境查询和版本清单五项只读功能。仅对可信客户端使用 `lsm mcp --allow-write`，该选项还允许安装和卸载。

</details>
