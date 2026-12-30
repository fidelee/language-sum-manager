# lsm 使用手册

[安装与下载](../README.md) · [83 项工具速查](tools.md) · [测试范围](verification.md)

本手册适用于 lsm 0.1.5。运行 `lsm --version` 确认版本。

## 第一次使用

在项目目录之外打开终端，直接运行 `lsm`。以 Node.js 为例，下面的操作会设置当前用户的默认版本。

1. 输入 `node` 过滤插件，按 `Enter` 切到表格。用 `↑`、`↓` 选中 `node`，按 `→` 或空格查看本机可用的版本。
2. 输入版本号或片段，例如 `22.14`。也可以留空浏览全部版本。按 `Enter` 切到版本表格，确认高亮行是所需版本。
3. 按 `i` 下载并安装。已有相同版本时直接切换。安装成功后会看到类似 `selected node@22.14.0` 的输出，运行 `lsm exec -- node --version` 验证。

**回车和 Tab 只在搜索框与表格之间切换。** 两页打开时都可以直接输入搜索词。若按 `i` 后搜索框多了一个字母，按退格删除它，再按 `Tab` 切到表格。

| 位置 | 按键 | 操作 |
| --- | --- | --- |
| 两页 | `↑` / `↓` | 上下移动一行。在搜索框按下时同时进入表格 |
| 任一表格 | `k` / `j`、`g` / `G`、`PgUp` / `PgDn` | 上下移动、跳到首末行、翻页 |
| 版本表格 | `i` / `l` / `s` | 安装或切换到所选版本，分别设为用户默认、[锁定到项目](#固定项目版本)、在临时子终端中使用。输入 `exit` 退出子终端 |
| 版本表格 | `r` | 重新查询当前插件的版本 |
| 版本表格 | `b` 或 `←` | 回到插件表格并保留搜索词与选中位置 |
| 两页 | `Esc` 或 `Ctrl+C` | 退出菜单 |

## 直接使用命令

标准输入或输出被重定向，或 `TERM=dumb` 时，无参数的 `lsm` 与 `lsm plugins` 一样打印插件清单并退出。脚本可用以下命令查询和安装。需要强制校验发布摘要时，使用带 `--require-checksum` 的安装命令。

```sh
lsm plugins
lsm search node --range 0,4
lsm use node@22.14.0 --require-checksum
lsm local node -c
lsm exec -- node --version
```

1. `plugins` 列出工具 ID、来源和名称。`search` 列出可下载的版本和网址，`0,4` 表示从第 0 项到第 4 项，最多五条。
2. `use` 下载并选择版本，已有相同安装时可直接切换。`--require-checksum` 要求能验证发布摘要。支持 SHA-256 和 SHA-512，缺少摘要或校验不符时停止安装。
3. `local node -c` 应打印 `22.14.0`。最后一行启动 Node.js，应打印 `v22.14.0`。两者分别回答“lsm 选中了什么版本”和“实际启动了什么程序”。

省略版本或写成 `node@latest` 会优先选择稳定版，实际候选受上游和平台影响。希望固定版本时，复制 `search` 列出的完整版本号。

## 让终端识别所选版本

已通过安装器启用 Shell 集成的用户，重新打开终端即可。只想让当前窗口生效时，选择下方对应命令。运行前请确认 `lsm` 指向可信的本机程序。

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

### 同一个工具选了多个版本，哪个生效？

| 优先级 | 操作 | 影响范围 |
| --- | --- | --- |
| 1 | `lsm use -s node@22.14.0` | 新开的交互式子 Shell。输入 `exit` 返回 |
| 2 | `lsm use -l node@22.14.0` | 最近的 `.lsm.lock` 所在目录和子目录，直到遇到另一份锁 |
| 3 | `lsm use node@22.14.0` | 当前用户的默认选择，保存在 `active.json` |

每个工具单独应用优先级。假设项目已锁定 Node.js 22.14.0，项目外需要另一个版本。以下命令会更新用户默认版本，请按需执行。

```sh
lsm use node@20.11.0 --require-checksum
lsm local node -c
```

仍在项目内时，第二行显示 `22.14.0`。离开项目并进入没有其他锁文件的目录，再运行 `lsm local node -c` 会看到 `20.11.0`。若要让项目也跟随用户默认版本，先备份锁文件，再移除对应键，保留其他工具和合法的 JSON 结构，最后执行 `lsm cdhook`。

Bash 在显示交互提示符时检查目录变化，zsh 和 Fish 在切换目录时刷新。PowerShell 切换目录后运行 `lsm cdhook`。子 Shell 中可用 `lsm session` 查看状态，`lsm nested` 会切换是否允许嵌套会话。

## 在另一台机器恢复工具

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
| 查看所有本地版本，识别 `<current>` 标记 | `lsm local` |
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
- 摘要不匹配时不要运行下载文件。核对来源、版本与上游校验文件后重试。缺少摘要时默认会警告，严格模式会拒绝安装。
- `lsm use rustup`、`lsm use cygwin` 和 `lsm use msys2` 提供安装器。Miniconda 和 Windows 便携 Git 还需运行 `lsm setup`。详见[各工具的启动命令与前置条件](tools.md)。

## 存储与扩展

默认数据目录为 `~/.lsm`。需要隔离测试环境时，可在运行 lsm 之前将 `LSM_HOME` 设为独立的绝对目录。`installed/<工具>/<版本>/payload` 保存工具文件，`plugins` 存放自定义插件，`cache` 保存缓存。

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
