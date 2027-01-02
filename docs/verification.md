# lsm 验证记录

## 一键安装实测

### v0.2.6 一键安装与升级

2027-01-02，从 [GitHub 正式发布页](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.6) 验证六个平台的安装和升级，共 [18 项通过](install-v0.2.6.txt)。每条升级路径都从校验过的 v0.2.5 正式包开始。

| 原生环境 | 一键首装 | `lsm update` | 脚本覆盖升级 |
| --- | --- | --- | --- |
| macOS ARM64（本机 26.7.5） | 通过 | 通过 | 通过 |
| macOS x64（macos-15-intel） | 通过 | 通过 | 通过 |
| Linux ARM64（ubuntu-24.04-arm） | 通过 | 通过 | 通过 |
| Linux x64（ubuntu-24.04） | 通过 | 通过 | 通过 |
| Windows ARM64（windows-11-arm） | 通过 | 通过 | 通过 |
| Windows x64（windows-2025） | 通过 | 通过 | 通过 |

**复测方法**　macOS ARM64 使用本机执行[同一份 Unix 测试脚本](https://github.com/fidelee/language-sum-manager/blob/0a9f2240196b099576b65137f63f5e992dd6425b/.github/unix.sh)，其余五个环境使用 GitHub Actions 托管运行器。首装使用 README 的一键命令。命令行升级先运行 `lsm update --check`，确认 GitHub Latest 为 v0.2.6。覆盖升级使用 `--force` 或 `-Force`。每次安装后核对版本、程序与压缩包内文件是否一致、`83 plugins`、状态目录标记和 Shell 初始化配置。插件数量只用于确认程序可运行，未逐项安装 83 个工具。

**Windows 修复**　[原包在精简 PATH 下无法启动](https://github.com/fidelee/language-sum-manager/actions/runs/53298063096)。两个架构都动态依赖 `libunwind.dll`，Git 自带的 DLL 可能掩盖问题。[重新构建](https://github.com/fidelee/language-sum-manager/actions/runs/53305057504)使用 Rust 1.95.0、LLVM-MinGW 20261215 和 `+crt-static`，用 `llvm-objdump -p` 确认导入表不含该 DLL。测试前只保留 Windows 系统目录和 System32。[候选包测试](https://github.com/fidelee/language-sum-manager/actions/runs/53305558929)将 Windows 安装脚本和 v0.2.5 临时副本的下载地址指向本机服务。上表使用替换后公开下载的正式文件，未修改下载地址。

本次仅替换两个 Windows ZIP 和 [SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.6/SHA256SUMS)。版本标签及原源码包未变。要复现修复，请使用[修复提交 c467bd0](https://github.com/fidelee/language-sum-manager/commit/c467bd0d243a2d9b2e58e9aa90d3d8c7b7e2e040) 中的 `.cargo/config.toml`。

| Windows 安装包 | SHA-256 |
| --- | --- |
| x64 | `f3f80b780487bd493149d20ddc3feb312b465e63024378904d76150e3b7d619c` |
| ARM64 | `7f8230cf0e2c127963508b631e189a62cf2b9b5a1bd09190048b2955105821b7` |

### v0.2.5 一键安装与升级

2026-12-31，在 Apple Silicon Mac 上用 Rust 1.101.0 和 `Cargo.lock` 锁定的依赖本地编译了 [v0.2.5 六个安装包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.5)，对应[提交 54d5b56](https://github.com/fidelee/language-sum-manager/commit/54d5b56e339ff72fd020792235ea569b0843f56c)。GitHub Latest 指向 v0.2.5，匿名下载的两个安装脚本、六个安装包及 [SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.5/SHA256SUMS) 均与本地文件逐字节一致。

| 实测环境 | 首次安装 | 同版重装 | 拒绝覆盖旧版 | 脚本升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |

**怎样验证**　在隔离用户目录运行 [README 一键安装命令](../README.md#一键安装)。升级时从校验过的 [v0.2.4 正式包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.4) 开始，分别测试 `lsm update` 和[脚本覆盖升级](../README.md#怎样从旧版升级)。重开终端，核对 `lsm 0.2.5`、程序 SHA-256、Shell 初始化、版本选择、项目锁及 `83 plugins`。这里统计的是插件目录条目，最近一次[逐项安装和切换测试](plugin-switch-v0.2.3.md)使用 v0.2.3。

**慢速下载**　安装脚本把压缩包下载时限从 5 分钟调至 60 分钟，校验清单仍为 5 分钟。发布前用新脚本从 GitHub 下载当时的最新版 v0.2.4，耗时 11 分 41 秒，安装后的二进制与正式包一致。发布后，Windows x64 使用 PowerShell 下载压缩包的四次测试均超过 5 分钟，最终全部下载完成并通过校验。

**测试环境与限制**　Linux 虚拟机首次解析 GitHub 域名失败。将宿主机的 DNS 解析结果写入临时虚拟机的 `/etc/hosts` 后，原命令可以正常执行，HTTPS 证书校验保持开启。Windows 使用 [Wine 兼容设置](../README.md#wine-兼容安装)，未在原生 Windows 上测试。Windows ARM64 的首装、脚本升级和自更新分三台独立虚拟机验证。自更新环境预装旧版时，PowerShell 进程被终止，退出码为 137。将虚拟机内存从 2304 MiB 增至 2560 MiB 并去掉冗余测试文件后，旧版预装和自更新均成功。

**新旧目录共存**　macOS ARM64 用两份真实 JDK 副本验证用户默认版本 27 → 21、项目锁定 27、离开项目恢复 21，核对 `JAVA_HOME` 和 `java -version`。Linux 和 Windows 的两个架构均用本地 HTTP 服务安装示例工具，v0.2.4 使用 `payload/`，v0.2.5 直接放在版本目录。断开服务后核对切换、清单导出与导入、卸载新版时保留旧版和自定义插件。

**发布前回归**　格式检查、Clippy 和 42 项 Rust 测试通过。macOS 两种架构各通过 92 项命令行、菜单和下载测试及 23 个子用例。另有 4 项安装目录、4 项进度和 17 项打包发布测试通过。Windows x64、ARM64 的离线检查分别通过 68 和 67 项。

### v0.2.4 一键安装与升级

2026-12-31，在 Apple Silicon Mac 上用 Rust 1.101.0 和锁定的依赖本地编译了 [v0.2.4 的六个安装包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.4)，对应[提交 abc2367](https://github.com/fidelee/language-sum-manager/commit/abc2367365c5b768990d3414dab4e5535a93911f)。发布后确认 GitHub Latest 指向 v0.2.4。匿名下载的两个安装脚本、六个压缩包和 [SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.4/SHA256SUMS) 均与本地文件逐字节一致。

| 实测环境 | 首次安装 | 同版重装 | 拒绝覆盖旧版 | 脚本升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 重试后通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 重试后通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 重试后通过 | 通过 | 通过 | 重试后通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 重试后通过 | 通过 | 通过 |

**测试方法**　在隔离用户目录执行 [README 一键命令](../README.md#一键安装)，重开终端核对 `lsm 0.2.4`、`83 plugins` 和程序 SHA-256。升级分别从校验过的 [v0.2.3 正式包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.3) 开始。普通安装命令遇到旧版时应拒绝覆盖。分别用 `lsm update` 和[带覆盖参数的安装脚本](../README.md#怎样从旧版升级)升级，检查 Shell 初始化、版本选择和项目锁。`83 plugins` 是插件目录计数。[上一版的插件逐项测试](plugin-switch-v0.2.3.md)使用 v0.2.3。

**网络中断**　macOS x64 首次执行 `lsm update` 时 TLS 连接提前关闭。核对旧程序和数据未变后，在原目录重复该命令成功，随后在全新目录重跑整组测试也通过。Debian x64 首装下载压缩包时遇到 `curl: (56)`，换用全新虚拟机执行原命令成功。两个 Windows 环境第一次用 `-Force` 升级时均遇到 `unexpected EOF`，旧程序和配置仍然完整。重试后都升至 v0.2.4。

**Wine 限制**　未在原生 Windows 上测试。Windows ARM64 按 [Wine 兼容说明](../README.md#wine-兼容安装)启动 PowerShell。首次在线安装时 Wine 在下载过程中以 `232` 退出，留下临时下载目录，未安装程序。换用独立虚拟机顺序复测后，首装和重装均成功。另一次连续离线检查的第三轮，PowerShell 在等待子进程退出时出现 `0x80131506`。旧程序、配置及项目锁校验一致，换用全新虚拟机按原命令连续复测三次均通过。这两种异常仍可能发生。

**切换和回归**　macOS ARM64 使用升级后的程序和两份真实 JDK 副本，在 `lsm l` 中按 `i` 将用户默认版本从 27 切到 21，再按 `l` 将项目锁定为 27。离开项目后恢复 21，`java -version` 与 `JAVA_HOME` 一致。其余架构用测试安装记录验证选择。格式检查、Clippy、42 项 Rust 测试通过。macOS 两种架构各通过 84 项命令行、菜单和下载测试，另有 4 项目录、4 项进度和 16 项打包发布测试通过。Windows x64 与 ARM64 的独立离线检查分别通过 68 和 67 项。

### v0.2.3 一键安装与升级

2026-12-31，在 Apple Silicon Mac 上使用 Rust 1.101.0 和锁定的依赖编译了 [v0.2.3 的六个安装包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.3)，对应[提交 979f55b](https://github.com/fidelee/language-sum-manager/commit/979f55baa167910907ccef7956e414d90779a9af)。发布后确认 GitHub Latest 指向 v0.2.3。匿名下载的两个安装脚本、六个压缩包和 [SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.3/SHA256SUMS) 均与本地文件逐字节一致。

| 实测环境 | 首次安装 | 同版重装 | 拒绝覆盖旧版 | 脚本升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 重试后通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |

**测试方法**　在独立用户目录运行 [README 一键命令](../README.md#一键安装)。首装和重装后重新启动 Shell，核对 `lsm 0.2.3`、`83 plugins` 和程序的 SHA-256。旧版来自 [v0.2.2 正式包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.2)，其压缩包和校验表均与 GitHub 记录一致。普通安装命令遇到旧版应退出并保留旧程序。升级分别从 v0.2.2 执行 `lsm update` 和[带覆盖参数的安装命令](../README.md#怎样从旧版升级)，核对原配置和项目锁。

**目录与终端**　两种 macOS 架构均验证了回车使用默认目录、输入带中文和空格的路径、重装保留旧路径，以及 `ZDOTDIR` 下只写入一份初始化配置。执行 `lsm ac` 后，输入 `lsm up` 再按 Tab 可以补全为 `lsm update`。Linux 和 Windows 两种架构也分别检查了默认目录和自定义路径。在线安装时，macOS 和 Linux 两种架构以及 Windows x64 均显示了墨绿色进度条。

**网络重试**　Debian x64 首轮已从 v0.2.2 升至 v0.2.3，随后在 v0.2.3 上执行 `lsm update --force` 重装时 TLS 连接提前关闭。在全新 QEMU 环境重跑整组测试后通过。Windows x64 测试前单独核对 GitHub 元数据时收到一次 HTTP 403，重试成功，实际一键安装和旧版升级均首次通过。

**本地版本切换**　在 macOS ARM64 升级后的隔离目录中使用两份真实 JDK 副本。通过 `lsm l` 选中 JDK，按 `i` 把用户默认版本从 27.0.1.0.3+5 切为 21.0.13.1+5。运行 `lsm l jdk` 后直接按 `l`，项目锁变为 27，离开项目后回到 21。逐步检查 `java -version`、`JAVA_HOME` 和可执行文件路径。macOS x64 拒绝加载 ARM64 的 JDK 记录，符合架构检查预期。macOS x64、Linux 和 Windows 使用对应架构的模拟安装记录验证同一组快捷键和选择文件。`83 plugins` 是插件目录计数，逐个下载、切换和导入的历史结果见 [v0.2.1 插件测试](plugin-switch-v0.2.1.md)。

**Wine 限制**　未在原生 Windows 上测试。ARM64 按 [Wine 兼容说明](../README.md#wine-兼容安装)启动 PowerShell。第一次离线完整性测试时，PowerShell 子进程在等待命令结束时出现 `0x80131506`。当时仍在验证暂存副本，尚未替换程序。使用相同命令在全新环境复测，67 项均通过。另在预装 v0.2.2 的环境连续运行三次离线安装脚本测试，旧程序、启动配置、项目锁和安装记录的校验值均未变。

**本地回归**　格式检查、Clippy 和 42 项 Rust 测试通过。macOS 两种架构各通过 74 项命令行与菜单测试，另通过 4 项安装目录、4 项进度和 16 项打包发布测试。Windows x64 与 ARM64 分别通过 68 和 67 项离线检查。两个 Linux 程序所需的最高 glibc 符号版本均为 2.28。

### v0.2.3 的 83 项插件复测

这轮在 macOS ARM64、Debian 13.8 x64（QEMU）和 Windows x64（Wine 11）运行了三个平台的 v0.2.3 正式程序。详见[各平台的版本对、依赖与限制](plugin-switch-v0.2.3.md)和[逐步结果 JSON](switch-results-v0.2.3.json)。本节记录插件安装与切换，前一节记录管理器自身的安装与升级。

**发布后修复**　三平台均用正式包复现了空安装和其他平台的记录被项目锁接受、下载正文中断后直接失败的问题。换用从同一份源码编译的修复版后，前者会报告异常，后者在第二次返回完整归档时通过校验并安装。另在 macOS 伪终端复现并修复了主菜单本地列表重新安装消失版本、把本地 `latest` 当作远端查询的问题。参见[验证步骤与恢复方式](plugin-switch-v0.2.3.md#问题与修复)。

**修复版回归**　macOS ARM64 通过 Rust 格式检查、Clippy 和 42 项 Rust 单元测试。Python 回归共 108 项通过，另有 78 个子测试通过，无跳过。包括 88 项命令行、菜单、进度和下载测试，4 项安装目录测试，以及 16 项打包和发布测试。打包测试使用六份正式程序核对目标架构，验证离线文档会带上本轮报告及 JSON。已发布的 v0.2.3 包保持原样。

### v0.2.2 一键安装与升级

2026-12-31，在 Apple Silicon Mac 上用 Rust 1.101.0 和锁定的依赖编译了 [v0.2.2 的六个安装包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.2)。发布后匿名下载了两个安装脚本、六个安装包和 [SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.2/SHA256SUMS)，内容均与本地文件一致。

| 实测环境 | 首次安装 | 同版重装 | 拒绝覆盖旧版 | 脚本升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 重试后通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 重试后通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 重试后通过 | 重试后通过 | 通过 |

**测试方法**　在独立用户目录运行 [README 一键命令](../README.md#一键安装)。重新打开终端后核对 `lsm 0.2.2`、`83 plugins` 及安装程序的 SHA-256。升级测试先核对 [v0.2.1 正式包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.1)。普通安装命令遇到旧版时应退出并提示使用覆盖参数。分别从旧版测试 `lsm update` 和 [带覆盖参数的安装脚本](../README.md#怎样从旧版升级)，确认原有设置保留。

**交互安装**　macOS 和 Linux 两种架构、Windows x64 均实测回车接受默认目录和墨绿色下载进度。macOS 还验证了带中文和空格的自定义路径、重装保留目录、`ZDOTDIR` 中的 `.zshrc` 仅初始化一次及 Tab 补全。Windows 使用 Wine，未在原生 Windows 上测试。ARM64 按 [Wine 兼容说明](../README.md#wine-兼容安装) 启动 PowerShell，串口环境显示纯文本下载提示。

**网络中断**　macOS x64 重装遇到 `curl: (18)`。macOS ARM64 的旧版自更新和 Windows x64 的下载也遇到连接提前关闭。中断后核对原程序未被替换。Windows x64 的覆盖保护首次验证通过，重复验证时也出现过中断。对下载中断的步骤重新执行原命令后通过，表中记录了各项首次验证的结果及是否需要重试。

**本地版本查询**　在测试安装目录写入 JDK 记录和两层 `.DS_Store` 文件。旧版能复现查询报错。升级后 `lsm l jdk -c` 能返回原选择，安装记录和 Finder 文件保留。这里用的是测试记录，`83 plugins` 只验证插件目录计数。逐个下载安装和切换的结果见 [v0.2.1 插件测试](plugin-switch-v0.2.1.md)。

**本地回归**　格式检查、Clippy、42 项 Rust 测试、macOS 两种架构各 68 项命令行和菜单测试、4 项目录测试、4 项安装进度测试及 16 项打包发布测试通过。Windows x64 和 ARM64 分别通过 68 项和 67 项离线检查。

### v0.2.1 一键安装与升级

2026-12-31，在 Apple Silicon Mac 上使用 Rust 1.101.0 和锁定依赖，本地编译了 [v0.2.1 的六个安装包](https://github.com/fidelee/language-sum-manager/releases/tag/v0.2.1)。标签对应 [提交 df529d2](https://github.com/fidelee/language-sum-manager/commit/df529d232e2c366813ea894a3dea51b4170888e7)。发布后，GitHub 最新正式版接口和 [releases/latest](https://github.com/fidelee/language-sum-manager/releases/latest) 均指向 v0.2.1。匿名下载的六个安装包、[SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.2.1/SHA256SUMS) 和两份在线安装脚本与本地逐字节一致。

| 实测环境 | 首装与同版重装 | 旧版保护 | 脚本覆盖升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 重试后通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 通过 | 通过 |

- **实际安装**　在独立用户目录运行 [README 一键命令](../README.md#一键安装)。安装后重开相应 Shell，确认 `lsm 0.2.1`、`83 plugins` 和实际安装程序的 SHA-256。Windows ARM64 按 [Wine 兼容安装说明](../README.md#wine-兼容安装)启动 PowerShell。没有在原生 Windows 上执行。
- **从 v0.1.9 升级**　先用 [v0.1.9 的校验表](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.9/SHA256SUMS) 核对旧包。在旧版上运行普通安装命令，退出码为 1，旧程序保留。`lsm update --check` 识别 v0.2.1 且不替换程序。分别从 v0.1.9 执行 `lsm update` 和[脚本覆盖升级](../README.md#怎样从旧版升级)，均得到 v0.2.1。核对了用户启动配置和项目 `.lsm.lock`，Windows 还检查了更新临时文件。
- **目录选择**　macOS 两种架构和 Windows 的在线交互安装都验证了回车选择默认目录。Linux 在线验证设置 `LSM_NONINTERACTIVE=1`，另在两种架构的终端用正式包验证目录提示。macOS、Linux 和 Windows x64 都验证了自定义路径及重装回车沿用原选择。Linux 还验证了从旧版升级时保留自定义目录和其中的缓存文件。
- **macOS 的 zsh**　设置 `SHELL=/bin/bash`，在自定义 `ZDOTDIR` 放入带有原配置的 `.zshrc`，然后执行一键安装。两种架构都正确选择了该文件，保留原内容，只写一个初始化块。重新打开 zsh 后，`lsm` 为函数，目录切换钩子已加载。另行重复执行 `lsm ac` 只添加一份补全配置。在新终端输入 `lsm up` 并按 Tab，得到 `lsm update`。
- **网络重试**　匿名下载检查曾遇到连接中断。macOS x64 的一键命令首次下载压缩包时也遇到 `curl: (18)`。在全新的测试目录重跑原命令后通过，所有成功安装的程序都与发布包一致。
- **本地回归**　Rust 格式检查、Clippy、41 项 Rust 测试、macOS 两种架构各 59 项 CLI 和菜单测试、4 项安装目录测试及 16 项打包发布测试通过。Windows x64 和 ARM64 分别通过 67 和 66 项离线检查。两个 Linux 程序所需的最高 glibc 符号版本均为 2.28。

### v0.2.1 的 83 项插件复测

三个环境分别检查 83 个插件，共 249 个组合。**239 个组合实装了两个不同版本，完成 A → B → A 切换，导入清单后恢复了原选择**。再次导出的 239 份清单都与原文件逐字节一致。另有 10 个组合没有匹配的安装包。

**238 个组合的入口命令三次均以 0 退出并有输出。** Wine 下的 `flutter.bat` 三次都超时，改用 SDK 自带的 Dart 查询时，依次返回了 Flutter 3.7.12 → 3.7.11 → 3.7.12。Groovy 和 WasmEdge 在 Wine 下输出了版本号，同时有额外报错。仓颉改用官网两版 SDK 补测，默认接口返回 429。详见[三平台结果和版本对](plugin-switch-v0.2.1.md)、[清单问题与复测](plugin-switch-v0.2.1.md#清单问题与修复)和[逐步记录](switch-results-v0.2.1.json)。

### 发布后的安装体验更新

更新后的在线脚本在 macOS ARM64、Debian x64（QEMU）和 Windows x64（Wine 11、PowerShell 7.4.22）实际下载安装 v0.2.1。三套程序均与正式包一致。终端可见墨绿色进度，默认数据目录和 Shell 初始化正常。Linux 另测了重定向输出。Wine 使用控制台原生颜色和实心块，80 列下未出现额外折行。

v0.2.2 发布前的本地构建另测了 `lsm install`、缓存安装、清单恢复和 `lsm l` 本地版本导航。`lsm l` 的工具列表改为只显示本机已安装的工具。正式版可用 `lsm l jdk` 直接按工具查询。这些程序内的改动不包含在已发布的 v0.2.1 二进制中。

在 macOS 终端用修复版执行 `lsm install maven@3.10.3`，看到按字节更新的墨绿色进度条，下载至 100% 后依次显示安装中和已安装。实际切换 3.10.3 → 3.10.2 → 3.10.3 后导出清单，在隔离数据目录删除两版，再用 `lsm import` 恢复两版。当前版本回到 3.10.3，再次导出的文件与原文件逐字节一致。

本次变更通过 Rust 格式检查、Clippy、42 项 Rust 测试，以及 89 项命令行、菜单、安装与打包测试。两套构建分别验证了[33 个命令及 30 个别名](usage.md#命令和简写)的帮助输出。

### v0.1.9 一键安装与升级

2026-12-31，使用 Rust 1.101.0 和锁定依赖，在 Apple Silicon Mac 上本地编译了 [v0.1.9](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.9) 的六个安装包。发布标签对应提交 [3a9b0e8](https://github.com/fidelee/language-sum-manager/commit/3a9b0e8eea67e417dd1376ad09df408bda920b6c)。发布后，GitHub 最新正式版接口和 [releases/latest](https://github.com/fidelee/language-sum-manager/releases/latest) 均指向 v0.1.9。匿名下载的六个安装包、[SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.9/SHA256SUMS) 和两份在线安装脚本均与本地文件一致。

| 实测环境 | 首装与同版重装 | 旧版保护 | 脚本覆盖升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 通过 | 通过 |

- **首次安装**　在独立用户目录运行 [README 的一键命令](../README.md#一键安装)，再运行一次。两次安装后均能启动 `lsm 0.1.9`、列出 83 个插件，程序摘要与对应平台的正式包一致。
- **从 v0.1.8 升级**　用 [v0.1.8 的校验表](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.8/SHA256SUMS) 核对旧包。已装旧版时，普通安装命令返回 `1` 并保留原程序，`lsm update --check` 能发现 v0.1.9 且不改动程序。分别从 v0.1.8 执行 `lsm update` 和[带覆盖参数的脚本](../README.md#怎样从旧版升级)，两种方式均升级到 v0.1.9。
- **配置与清理**　macOS 的 `.zshrc`、Linux 的 `.bashrc` 和项目 `.lsm.lock` 内容保持不变。Windows 两种架构的 PowerShell 初始化块均只有一处，自更新后安装目录中只剩 `lsm.exe`。ARM64 使用 [Wine 兼容命令](../README.md#wine-兼容安装)，按回车选择默认目录 `C:\users\lsm\.lsm`。本轮未在原生 Windows 上运行。
- **本地回归**　格式检查、Clippy、41 项 Rust 测试、macOS ARM64 的 61 项命令行、菜单及安装目录测试、Rosetta x64 的 57 项命令行和菜单测试、16 项打包发布测试均通过。Windows x64 和 ARM64 分别通过 67 和 66 项离线检查。Linux 包需要的最高 glibc 符号版本为 2.28。

### v0.1.9 的 83 项插件复测

在 macOS ARM64、Debian 13.8 x64（QEMU）和 Windows x64（Wine 11）分别检查 83 项插件。239 个有包的组合均完成双版本实装、切换、导出、导入恢复和逐字节再导出比对，另外 10 个组合没有匹配包。**238 个组合的入口命令三次均以 0 退出并有输出。** Wine 下的 `flutter.bat` 三次都超时。改用 SDK 自带的 Dart 启动 Flutter，读到的版本依次为 3.7.12 → 3.7.11 → 3.7.12。Groovy 和 WasmEdge 在 Wine 下输出了版本号且退出码为 0，同时有额外报错。Cygwin、MSYS2、Rustup 仅检查安装器入口。

[逐项版本和限制](plugin-switch-v0.1.9.md) · [逐步结果 JSON](switch-results-v0.1.9.json) · [两项清单问题与三平台补丁复测](plugin-switch-v0.1.9.md#清单问题与修复) · [上轮 v0.1.8 实测](plugin-switch-v0.1.8.md)

### v0.1.8 一键安装与升级

2026-12-31 在 Apple Silicon Mac 上使用 Rust 1.101.0 和锁定依赖本地编译六个安装包。[v0.1.8](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.8) 对应提交 [590940f](https://github.com/fidelee/language-sum-manager/commit/590940ff92dc613b6acd41f9d8f25cb0f073be32)。发布后，GitHub 最新正式版接口和 `releases/latest` 均指向 v0.1.8。匿名下载的六个安装包、[SHA256SUMS](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.8/SHA256SUMS) 和两份在线安装脚本均与本地文件逐字节一致。升级前也用 [v0.1.7 的校验表](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.7/SHA256SUMS) 核对了旧版安装包。

| 实测环境 | 首装与同版重装 | 保留已有旧版 | 脚本覆盖升级 | `lsm update` 升级 | `lsm update --force` 重装 |
| --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 通过 | 通过 |

- **首装和旧版保护**　在独立用户目录运行 [README 的一键命令](../README.md#一键安装)，再运行一次。已装 v0.1.7 时，普通命令返回 `1` 并保留原程序，`lsm update --check` 也不改动程序。
- **两种升级方式**　每次均从 v0.1.7 正式包开始，分别运行 [带覆盖参数的脚本](../README.md#怎样从旧版升级)和 `lsm update`。新进程均报告 `lsm 0.1.8` 和 83 个插件，程序与对应正式包一致。macOS 的 `.zshrc`、Linux 的 `.bashrc` 和项目 `.lsm.lock` 内容保持不变。
- **Windows 清理**　两种架构自更新后，测试安装目录均只剩 `lsm.exe`，未见旧程序或 `.lsm-update-*` 目录。ARM64 使用 [Wine 兼容命令](../README.md#wine-兼容安装)，在数据目录提示处按回车后使用 `C:\users\lsm\.lsm`。本轮没有在原生 Windows 上运行。
- **本地回归**　格式检查、Clippy、41 项 Rust 测试、macOS ARM64 的 60 项命令行、交互菜单及安装目录测试、Rosetta x64 的 56 项命令行和菜单测试、16 项打包发布测试均通过。Windows x64 和 ARM64 分别通过 67 和 66 项离线检查。Linux 包需要的最高 glibc 符号版本为 2.28。

### v0.1.8 的 83 项插件复测

2026-12-31 在 macOS ARM64、Debian 13.8 x64（QEMU）和 Windows x64（Wine 11）分别使用 v0.1.8 正式包。249 个组合中有 10 个没有匹配包。其余 239 个均完成双版本安装、A → B → A 切换、入口路径检查和清单导入恢复，再次导出的清单与原文件逐字节相同。238 个组合的标准入口三次启动均有输出且退出码为 0。Wine 中的 `flutter.bat` 超时，改用 SDK 自带的 Dart 单独验证了两个版本。[查看逐项结果和环境限制](plugin-switch-v0.1.8.md) · [下载 JSON 记录](switch-results-v0.1.8.json)

**发布后的源码修复**　手写清单中的 `latest` 可能让 v0.1.8 误选其他来源的同版本安装。`main` 已在版本解析后复核来源。上述三个环境的本地构建均通过冲突保护、正常清单恢复和 Ninja、fd 双版本回归。[查看复现步骤](plugin-switch-v0.1.8.md#main-分支的修复与复测)

### v0.1.7 安装、迁移和自更新

2026-12-30 在 Apple Silicon Mac 上用 Rust 1.101.0 和锁定依赖本地编译 [v0.1.7](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.7)，对应提交 [8c2da50](https://github.com/fidelee/language-sum-manager/commit/8c2da50adcc75b80add837e72c1bccb3356fd798)。发布后核对了 GitHub 最新正式版接口和 `releases/latest` 跳转。匿名下载的六个安装包、[校验清单](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.7/SHA256SUMS)、`install.sh` 和 `install.ps1` 均与本地文件逐字节一致。

| 实测环境 | 首装与同版重装 | 旧版保护 | 脚本从 v0.1.6 升级 | `lsm update` 从 v0.1.6 升级 | v0.1.7 强制自更新 |
| --- | --- | --- | --- | --- | --- |
| macOS ARM64 · 原生 | 通过 | 通过 | 通过 | 通过 | 通过 |
| macOS x64 · Rosetta | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 ARM64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Debian 13.8 x64 · QEMU | 通过 | 通过 | 通过 | 通过 | 通过 |
| Windows ARM64 · Wine 12.0-rc3 · PowerShell 7.7.1 | 通过 | 通过 | 通过 | 升级成功，旧版有残留 | 通过，清理完成 |
| Windows x64 · Wine 11 · PowerShell 7.4.22 | 通过 | 通过 | 通过 | 升级成功，旧版有残留 | 通过，清理完成 |

普通命令遇到已安装的不同版本时退出码为 `1`，旧程序保持不变。分别用 [README 的安装脚本](../README.md#怎样从旧版升级)和 `lsm update` 升级，六个平台都能在新进程中看到 `lsm 0.1.7` 和 83 项插件，程序摘要与安装包内一致。`lsm update --check` 只检查，不替换文件。macOS 和 Linux 的启动配置及测试项目锁未改变。Windows ARM64 使用 [Wine 专用启动命令](../README.md#wine-兼容安装)。两种 Windows 架构均未在原生 Windows 上验证。

**迁移验证**　沿用 macOS 导出的三项清单，在六个独立环境中执行 `lsm import --dry-run` 和 `lsm import --require-checksum`，下载 Ninja 1.13.2、1.13.1 和 fzf 0.76.0。逐一运行 `lsm exec -- ninja --version` 和 `lsm exec -- fzf --version`，结果为 1.13.1 和 0.76.0。再次导出的 JSON 与原文件一致。手动切到 1.13.2 后执行 `lsm import`，六处都恢复到了 1.13.1。

**Windows 残留复测**　用 [PowerShell 回归脚本](../tests/windows/update.ps1) 在 Wine x64 复现了 v0.1.6 的残留，另用独立进程复现了立即关闭终端时旧程序未被删除的情况。修复构建通过以上两项测试。在 Wine ARM64 中还用包含修复的本地临时构建 `0.1.6-rc.1` 升级到当时的公开版 v0.1.6，退出后测试目录仅有校验通过的 `lsm.exe`。

**首次跨版本升级**　从 Windows v0.1.6 执行 `lsm update` 时，负责清理的是 v0.1.6。两种 Wine 架构下都成功升级到 v0.1.7，但各留下一个含解压文件的 `.lsm-update-*` 目录。推荐这一次运行 [PowerShell 安装命令并加 `-Force`](../README.md#怎样从旧版升级)。用 v0.1.7 本身执行 `lsm update --force` 时，两个架构都通过了清理检查。新版只处理自己创建的目录，避免误删历史备份。

**本地回归**　格式检查、Clippy 和 40 项 Rust 单元测试通过。macOS ARM64 的 55 项命令行、伪终端及安装目录测试和 16 项打包发布测试全部通过，另有 60 项子测试。Rosetta x64 的 51 项命令行及伪终端测试通过。Windows x64、ARM64 分别通过 67、66 项离线检查。两个 Linux 包需要的最高 glibc 符号版本为 2.28。Windows 包的 DLL 导入表和 v0.1.6 相同。

### v0.1.7 的 83 项插件复测

2026-12-31 在 macOS ARM64、Debian 13.8 x64（QEMU）及 Windows x64（Wine 11）分别用正式包查询 83 项工具。每个有匹配包的插件都从清单实际安装两个版本，依次选择 A、B、A。导出后改选 B，用原清单恢复 A，逐字节比较再次导出的文件。路径与程序启动分开统计，完整结果见[逐项版本、限制与修复](plugin-switch-v0.1.7.md)和[逐步记录](switch-results-v0.1.7.json)。

本轮还分别用三个环境的本地构建复测了清单来源冲突、空目录和选择恢复。发布包和后续修复的结果分开记录。之前的[插件切换记录](plugin-switch-v0.1.5.md)仍可查阅。

### v0.1.6 安装、更新和清单恢复

2026-12-30 在 Apple Silicon Mac 上用 Rust 1.101.0 和锁定依赖编译 [v0.1.6](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.6)，对应提交 [1cc1f60](https://github.com/fidelee/language-sum-manager/commit/1cc1f609a230a0578213519ea452a71f8a26e968)。发布时 GitHub Latest 指向该版本，匿名下载的六个包、校验清单和两个安装脚本与本地文件逐字节一致。

在 macOS ARM64、Rosetta x64、QEMU 中的 Debian 13.8 ARM64 和 x64、Wine 11 x64 与 Wine 12.0-rc3 ARM64 中，分别完成首次安装、同版重装、保留旧版、从 v0.1.5 强制升级。六个平台都能打开新终端并列出 83 个插件。PowerShell 分别为 7.4.22 和 7.7.1，ARM64 使用 [Wine 专用启动命令](../README.md#wine-兼容安装)，未做原生 Windows 验证。

**清单恢复**　在 macOS ARM64 上安装 Ninja 1.13.2、1.13.1 和 fzf 0.76.0，选择较旧的 Ninja 1.13.1。将同一份 `lsm-export.json` 导入六个独立环境。逐一预览、使用 `--require-checksum` 下载、运行两个工具并重新导出。六份清单均与原文件一致。改选 Ninja 1.13.2 再导入后，实际执行的版本均恢复为 1.13.1。Wine x64 一次中途退出后重试成功，另用空目录完成全新导入。

**自更新**　六个目标均通过 `lsm update --check` 和同版 `--force`，替换后的程序与对应正式包一致。macOS ARM64 还用本地临时构建 `0.1.6-rc.1` 运行 `lsm update` 自动升级到正式版。Wine x64 中发现更新完成后有解压文件残留，立即关闭终端时旧程序也可能留下。v0.1.7 的测试单独记录这一问题。

- Rust 单元测试 40 项通过，格式检查和 Clippy 通过。覆盖六种平台匹配、更新包损坏、程序摘要或版本不符时保留原文件，以及候选文件验证通过后替换。
- macOS ARM64 通过 71 项测试和 60 项子测试。Rosetta x64 通过 29 项命令行和 22 项伪终端测试。覆盖清单恢复、搜索、版本选择、项目锁、临时会话、卸载确认、取消下载、分段传输、脚本输出、目录持久化和 zsh 初始化。
- macOS 两种架构安装器均通过校验。Debian x64、ARM64 均通过离线首次安装、同版重装、旧版保护和从 v0.1.5 升级，保留原配置和项目锁。Windows x64、ARM64 在 Wine 中通过 PowerShell 安装、错误架构和摘要拒绝、重复安装及完整性测试。
- [83 个插件的三平台测试](plugin-switch-v0.1.5.md) 使用已发布的 v0.1.5，修复后的 V 和便携 Git 另列复测，详情见[逐步结果](switch-results-v0.1.5.json)。

### v0.1.5 安装与升级

2026-12-30 在 Apple Silicon Mac 上用 Rust 1.101.0 本地编译六个目标。[v0.1.5](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.5) 对应提交 [3e3dc1f](https://github.com/fidelee/language-sum-manager/commit/3e3dc1fac21a9ac3ded3bb91b74bdaca0b18fb8e)。发布后，GitHub 最新版接口和公开的 `releases/latest` 链接均指向该版本。匿名下载的六个安装包、[校验清单](https://github.com/fidelee/language-sum-manager/releases/download/v0.1.5/SHA256SUMS)和两个在线安装脚本均与本地文件逐字节一致。

每组先在干净的用户环境中执行两次 [README 一键命令](../README.md#一键安装)，再在另一套环境中安装正式版 `v0.1.4`。普通安装命令返回 `1` 并保留旧版程序，使用[升级命令](../README.md#怎样从旧版升级)后返回 `0`。每步都重新启动 Shell，核对程序 SHA-256、命令初始化、版本和插件数量。下表按通过次数和执行次数统计。

| 实测环境 | 全新安装 | 同版重装 | 保留 v0.1.4 | 升级至 v0.1.5 |
| --- | --- | --- | --- | --- |
| macOS 26.4 ARM64，原生 zsh | 1/1 | 1/1 | 1/1 | 1/1 |
| macOS 26.4 x64，Rosetta zsh | 1/1 | 1/1 | 1/1 | 1/1 |
| Linux x64，QEMU Debian 13.8，Bash | 1/1 | 1/1 | 1/1 | 1/1 |
| Linux ARM64，QEMU Debian 13.8，Bash | 1/1 | 1/1 | 1/1 | 1/1 |
| Windows x64，Wine 11.0，PowerShell 7.4.22 | 1/1 | 1/1 | 1/1 | 1/1 |
| Windows ARM64，Wine 12.0-rc3，PowerShell 7.7.1 | 2/2 | 2/2 | 2/2 | 2/2 |

升级后，六个平台都显示 `lsm 0.1.5`，插件清单包含 83 项。macOS 和 Linux 的 Shell 初始化配置与测试项目的 `.lsm.lock` 保持不变。Windows 用户 PATH 中只有一条安装目录记录，`$PROFILE` 中只有一段初始化配置，未发现安装临时目录残留。

**Windows 测试范围**　两个架构均在 Wine 下运行 Windows 程序，未在原生 Windows 上验证。ARM64 使用 [Wine 专用启动命令](../README.md#wine-兼容安装)，两轮测试各使用两个独立环境，均未观察到 PowerShell 异常退出。

**构建与回归**　六个目标均通过离线安装检查。Linux 两个包所需的最高 glibc 符号版本为 2.28。Rust 格式检查、Clippy、34 项单元测试和 16 项打包及发布测试通过。两个 macOS 目标各通过 20 项命令行测试和 14 项伪终端测试。Windows x64 和 ARM64 分别通过 67 项和 66 项离线检查，差异来自额外校验的一份 ZIP。本轮只核对插件清单，[83 个插件的下载安装与切换记录](plugin-switch.md)沿用此前的实测结果。

### Windows ARM64 在 Wine 下的 PowerShell 复测

2026-12-30 更新了 [main 分支的在线安装脚本](https://github.com/fidelee/language-sum-manager/commit/cf1dabf5422b17e77326448a62655904d7a5a033)。本次沿用已发布的 `v0.1.3` 和 `v0.1.4` 正式包，未修改标签、ZIP 或包内的离线脚本。复测使用本地 QEMU、Debian 13.8 ARM64 和 Wine 12.0-rc3，执行 [README 中的 PowerShell 命令](../README.md#wine-兼容安装)。

**公开命令的实测结果**　表中记录符合预期的次数与总次数。4 轮均未遇到异常退出，无需重试。每轮分别为新装组、升级组创建独立环境，共使用 8 个全新 Wine 用户环境。

| Windows ARM64 PowerShell | 首装 | 重装 | 保护 v0.1.3 | 升级到 v0.1.4 |
| --- | --- | --- | --- | --- |
| 7.7.1 · .NET 11.0.1 | 3/3 | 3/3 | 3/3 | 3/3 |
| 7.4.22 · .NET 8.0.33 | 1/1 | 1/1 | 1/1 | 1/1 |

**旧脚本的故障**　ARM64 PowerShell 7.7.1 曾在等待暂存的 `lsm.exe --version` 时报告 CoreCLR 错误 `0x80131506`，进程以 `5` 退出，目标目录没有新程序。另开完全不加载配置、不运行 lsm 的 PowerShell，8 次中有 1 次在创建会话时出现同样的错误。7.4.22 还复现了 `Destination is too short`，当时进程返回 `0`，但程序没有安装。

**为什么需要两处调整**

- 在线脚本按 64 KiB 分块读取，限制总字节数和下载时间，在同一个独占文件上校验 SHA-256 和解压。仅在 Wine 的 ARM64 PowerShell Core 中，脚本为安装期间申请临时的 `NoGCRegion`，减少垃圾回收打断进程等待的机会。申请失败会在下载前报错。调用方已有的区域由调用方管理。
- PowerShell 也可能在运行脚本前退出。按 README 在 Wine 启动前设置 `DOTNET_GCgen0size=0x8000000`，80 次独立的 `-NoProfile` 启动均成功。只设置这个变量、仍用旧下载脚本时，5 次联网重装中仍有 1 次异常退出。安装和升级使用 `-NoProfile`，验证时重新加载配置。

**验证方法**　先核对 GitHub 公开安装脚本的 SHA-256，再由 Windows PowerShell 通过 HTTPS 获取最新校验清单和 Windows ARM64 ZIP。新装组连续执行两次普通命令。升级组先从正式 ZIP 安装 `v0.1.3`，再确认普通命令返回 `1` 并保留原文件，最后执行 `-Force` 升级。全程启用证书验证。安装和升级均由 PowerShell 完成。

每步都在新 PowerShell 进程中检查版本、安装文件 SHA-256、`lsm` 函数、插件清单数量 `83`，并确认用户 PATH 和 `$PROFILE` 中各一条配置。另查临时目录和暂存程序是否清理干净。这里的插件数只验证清单，不代表逐个下载安装了 83 个插件。

| Windows ARM64 程序 | 预期 SHA-256 |
| --- | --- |
| `lsm 0.1.3` | `f493919aae1ee029ed62e44fdbbd11bafed7944880498ec045dca9140dd68a83` |
| `lsm 0.1.4` | `a8905f134ed235735eeebe020ccecbfdb65400106eb8b9154c7df5ced54edb9c` |

**其他回归**　Windows x64 在 Wine 11 和 PowerShell 7.4.22 下使用原有公开命令，首装、重装、旧版保护、升级和重开验证均通过。离线测试在 ARM64 和 x64 下分别通过 66 项和 67 项，差异来自额外校验的一份 ZIP。macOS PowerShell 通过 50 项下载脚本测试，含 8 份 Windows 历史安装包。12 项发布测试全部通过。

**对照和限制**　候选脚本在默认启动方式下仍遇到过一次 PowerShell 7.7.1 创建会话时退出，脚本当时尚未执行。7.4.22 也曾在运行候选脚本前核验旧版时出现 `ConvertFrom-Json` 管道绑定错误，重开后通过。表中仅统计最终发布后按 README 启动的公开命令。未在原生 Windows 上验证，也没有修改 Wine 或 .NET 运行时。

### v0.1.4 安装与升级

2026-12-30 在 Apple Silicon Mac 上用 Rust 1.101.0 本地编译六个目标，发布 [v0.1.4](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.4)。标签指向 [4223cd6](https://github.com/fidelee/language-sum-manager/commit/4223cd6aae6d53ff7d56cc19aab33333bad479bd)。GitHub 的 Latest 页面和最新正式版接口均指向该版本。匿名重新下载的六个包、校验清单及两个一键安装脚本均与本地文件逐字节一致。

在独立用户目录中执行 [README 一键命令](../README.md#一键安装)两次。另用正式包安装 `v0.1.3`，确认普通安装返回 `1`，旧程序的 SHA-256 和版本保持不变。再执行[显式升级命令](../README.md#怎样从旧版升级)，核对程序摘要、`lsm 0.1.4` 和 `83 plugins`。旧版保护返回 `1` 表示符合预期。

| 测试环境 | 首装和重装 | 旧版保护 | 从 v0.1.3 升级 | 复查结果 |
| --- | --- | --- | --- | --- |
| macOS ARM64，原生 | 通过 | 通过 | 通过 | 重开登录 zsh，初始化函数可用，`.zshrc` 和项目锁未改变 |
| macOS x64，Rosetta | 通过 | 通过 | 通过 | 自动选择 Intel 包，复查同上 |
| Debian 13.8 x64，QEMU | 通过 | 通过 | 通过 | 普通用户重开交互式和登录 Bash，`.bashrc` 保持一处初始化 |
| Debian 13.8 ARM64，QEMU | 通过 | 通过 | 通过 | 自动选择 ARM64 包，复查同上 |
| Windows x64，Wine 11.0 | 通过 | 通过 | 通过 | PowerShell 7.4.22 重开后识别 `lsm` 函数，PATH 和 `$PROFILE` 各一处配置 |
| Windows ARM64，Wine 10 | 通过 | 通过 | 通过 | 用 [`--wine`](../README.md#wine-兼容安装) 在线安装、离线回退到 `v0.1.3`，再用 `--force` 升级 |

**Windows 测试范围**　两个架构都使用真实的 Windows 可执行文件，未在原生 Windows 上测试。Wine 10 的兼容命令不依赖 PowerShell，不改 PATH 或配置文件。首次创建 Wine 环境时出现系统组件警告，五次操作的程序摘要、版本和插件数量均符合预期，未发现安装临时目录残留。

**修复前的 Windows ARM64 PowerShell 对照**　以下测试使用 QEMU 中的 Debian 13.8 ARM64 和 Wine 12.0-rc3，启用 HTTPS 证书校验。判定通过要求安装命令正常退出，且新开的 PowerShell 能核对版本和文件摘要。

- **7.7.1**　断网解压正式 ZIP 后执行 `.\install.ps1 -Setup` 和重开终端均返回 `0`。默认启动参数下两次在线首装显示 `Downloading` 后遇到 CoreCLR 错误 `0x80131506`，退出码 `5`。以 `pwsh.exe -MTA` 启动后，首次安装、重装和旧版保护成功。第一轮 `-Force` 升级命令返回 `0`，重开 PowerShell 复查时仍以 `5` 退出。在全新虚拟机上用相同的 `-MTA` 参数再次升级并重开终端，均返回 `0`，版本、摘要、插件数和终端配置正确。该组合仍有间歇性失败。
- **7.6.11**　新装和重开验证通过。重装命令返回 `0`，但重开 PowerShell 验证时出现 CoreCLR 错误，退出码 `5`。升级测试在确认旧版保护时也遇到此异常，未执行到 `-Force`。
- **7.4.22**　首次执行升级命令时创建脚本块失败。另一次升级和一次新装在读取下载结果时报告 `Destination is too short`，进程却返回 `0`。复核时升级环境仍显示 `lsm 0.1.3`，新装环境中没有 `lsm.exe`，两项均未通过。

**本地构建检查**　两个 Linux 包使用 cargo-zigbuild 和 Zig 0.14.1，所需最高 glibc 符号版本为 2.28。两个 Windows 包由 LLVM-MinGW 交叉编译，PE 目标和导入表均已核对。六个包均核对了包内程序、`TARGET`、安装脚本及校验清单。

**自动化测试**　Rust 格式检查、Clippy 和 34 项单元测试通过。两个 macOS 目标各通过 20 项命令行、14 项伪终端测试和离线安装检查。4 项打包和 12 项发布测试通过，无跳过。`v0.1.4` 未修改 Rust 依赖或插件定义。本轮核验插件清单，未重新安装全部 83 个插件，[逐项实测](plugin-switch.md)沿用历史记录。

两个 Windows 架构各通过 34 项下载脚本、19 项安装配置和 4 项完整性检查。ARM64 首轮回归在执行安装器检查前出现上述 CoreCLR 异常，换用相同配置的全新断网虚拟机后 57 项全部通过。

### v0.1.3 Windows ARM64 修复复测

2026-12-30，使用 [450b398](https://github.com/fidelee/language-sum-manager/commit/450b39843b38cc140b6e8d240c9f9a5762693290) 的安装脚本和已发布的 `v0.1.3` 安装包复测。两个测试环境均在本地 QEMU 中运行 Debian 13.8 ARM64 和 Wine。在线测试直接执行 [README 的公开命令](../README.md#一键安装)，先核对了 GitHub 上的脚本与该提交一致。未关闭 HTTPS 证书校验。

| 场景 | Wine 12.0-rc3 · Windows ARM64 PowerShell 7.7.1 | Wine 10 · Linux 终端运行 [`--wine`](../README.md#wine-兼容安装) |
| --- | --- | --- |
| 一键安装 | 首装、同版本重装和重开 PowerShell 均返回 `0` | 在全新 Wine 环境中安装 `0.1.3`，返回 `0` |
| 离线安装 | 解压正式 ZIP 后运行 `.\install.ps1 -Setup`，安装和重开 PowerShell 均返回 `0` | 本地提供 ZIP 和校验清单，用 `--offline` 和 `--force` 回退到 `0.1.2`，返回 `0` |
| 保护旧版 | 已装 `0.1.2` 时普通安装返回 `1`，旧文件摘要不变 | 同样拒绝覆盖，保留 `0.1.2` |
| [显式升级](../README.md#怎样从旧版升级) | 加 `-Force` 后从 `0.1.2` 升到 `0.1.3`，返回 `0` | 加 `--force` 后从 `0.1.2` 升到 `0.1.3`，返回 `0` |

两条路径均核对了程序版本、`lsm.exe` 的 SHA-256 和 `83 plugins`，未发现安装临时目录残留。重开 PowerShell 后，`lsm` 是函数，用户 PATH 和 `$PROFILE` 中各只有一处配置。兼容模式通过 Wine 运行安装后的完整路径，不写入终端配置。这里仅检查插件清单，[逐项安装测试](plugin-switch.md)未覆盖 Windows ARM64。两种 Windows 架构都未做原生系统测试。

**故障定位**

- 能联网的 ARM64 PowerShell 复现了安装后报错。旧脚本解压整份 ZIP 后，`Remove-Item -Recurse` 清理文档目录时报“目录非空”，进程返回 `1`。新脚本只提取 `install.ps1`、`TARGET`、`SHA256SUMS`、`lsm.exe`，用 `Directory.Delete` 清理临时目录。缺失、重复或超出大小限制的必需文件会阻止安装。
- Wine 10 中的 PowerShell 7.4.22 曾在下载脚本前报证书错误，离线时写完文件后以 `139` 退出。单独启动 PowerShell 也出现过 `139`。原 ZIP 内的安装器未改动，在 Wine 12.0-rc3 中正常退出。复测使用单核、`DOTNET_PROCESSOR_COUNT=1` 和默认 JIT，另一次关闭分层编译的试验触发过运行时错误。旧环境请用 `--wine`，该模式无需 PowerShell。

**回归检查**　[安装器](../tests/install_windows.ps1)与[下载脚本](../tests/install_release_windows.ps1)在 ARM64 下合计通过 57 项，在 Wine 11.0 x64 和 Windows 版 PowerShell 7.4.22 下合计通过 58 项。x64 还验证了在线安装和通过 GitHub 公开命令重装。macOS ARM64 和 Rosetta x64 各用公开命令重测了正常安装。

### v0.1.3 首发记录（修复前）

2026-12-30 发布 [v0.1.3](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.3) 后，GitHub 的 Latest 页面、最新正式版 API 和匿名下载的 `SHA256SUMS` 均指向本版。标签对应提交 [a707bb5](https://github.com/fidelee/language-sum-manager/commit/a707bb545095acd139bde599d07f90097dfd4297)。六个安装包和校验清单的大小、SHA-256 都与 GitHub 返回的附件记录一致。

从 [README](../README.md#一键安装) 中的公开地址重新下载了安装脚本、校验清单和全部六个安装包，确认内容与发布时的本地文件逐字节一致。下面列出实际执行一键命令的范围。在线测试均使用隔离的用户目录，没有预置 lsm 的下载缓存。

| 运行环境 | 首次安装与重装 | 从 0.1.2 升级 | 终端与程序验证 |
| --- | --- | --- | --- |
| macOS 26.4 ARM64，原生 | 通过 | 通过 | 新开交互式登录 zsh，自动选择 Apple Silicon 包 |
| macOS 26.4 x64，Rosetta | 通过 | 通过 | 在 Intel 模式的 zsh 中选中并运行 x64 包 |
| Debian 13.8 x64，QEMU | 通过 | 通过 | 普通用户，分别重开交互式与登录 Bash |
| Debian 13.8 ARM64，QEMU | 通过 | 通过 | 同上，下载并运行 ARM64 包 |
| Windows x64，Wine 11.0 | 通过 | 通过 | Windows 版 PowerShell 7.4.22，重开后 `lsm` 为 `Function` |
| Windows ARM64，Wine 10.0 | 首装未通过，未重装 | 未测试 | 在 QEMU 的 Debian ARM64 客体中运行 Windows ARM64 版 `lsm.exe`，核对版本、帮助与 83 项插件清单 |

前五个环境各执行四次在线操作。按 [README 一键命令](../README.md#一键安装)安装两次，再用已校验的 `0.1.2` 验证普通命令拒绝覆盖并保留原文件，最后按[升级命令](../README.md#怎样从旧版升级)显式替换。三次成功安装后均重开终端，确认 `lsm --version` 输出 `lsm 0.1.3`，`lsm plugins` 末行是 `83 plugins`，二进制 SHA-256 与本地构建一致。Shell 启动配置只有一处初始化标记，Windows x64 的用户 PATH 中只有一个安装目录。

**首发时的 Windows ARM64 结果**　Windows 版 PowerShell 7.4.22 在 Wine 10 中执行 `irm` 时报告证书链错误，安装程序没有启动。补齐 Wine 组件后，重试时 Wine 报告栈溢出。同一虚拟机中的 Linux `curl` 能通过 HTTPS 获取与仓库一致的脚本。测试全程保留证书校验。

另在断网环境解压 ARM64 ZIP，运行包内 `.\install.ps1 -Setup`。脚本输出 `Installed`，写入的 `lsm.exe` 与包内文件 SHA-256 相同。新开的 PowerShell 能识别 `lsm` 函数、读取 `lsm 0.1.3` 和 83 项插件，用户 PATH 与初始化标记各有一处。由于安装进程以状态码 `139` 退出，离线安装未记为通过。

以上 Windows 测试使用 Wine，未覆盖原生 Windows。读取 83 项清单不代表重新安装了全部插件，逐项实装见[插件测试](plugin-switch.md)。

### v0.1.3 本地构建与回归

在 Apple Silicon Mac 上用 Rust 1.101.0、锁定的依赖和 Release 配置构建六个目标。两个 Linux GNU 目标通过 cargo-zigbuild 构建，ELF 需要的最高 glibc 符号版本均为 2.28。两个 Windows 目标用 LLVM-MinGW 构建，核对了 PE 架构和导入表。六份包内的 `TARGET`、安装脚本、可执行文件与 SHA-256 均已核对。

| 检查 | 实际结果 |
| --- | --- |
| Rust | `cargo fmt --check`、Clippy（警告视为错误）通过，34 项测试通过 |
| macOS ARM64 与 x64 | 每个目标各通过 20 项 CLI 和 14 项伪终端测试。离线安装器通过重复安装、拒绝覆盖、显式替换、架构错误和摘要错误检查 |
| 打包与发布 | 4 项打包测试、8 项发布测试通过。使用六个真实程序检查目标匹配，按 Cargo 版本核对 README 的七个固定链接，并从 ARM64 Mac 包安装后检查实际版本 |
| Windows x64 · Wine 11.0 | Windows 版 PowerShell 7.4.22 通过下载流程 32 项、安装与配置 19 项、文件完整性 4 项检查 |

## 插件下载安装与版本切换

查看[83 个插件的 Linux 和 Windows 逐项实测](plugin-switch.md)。记录涵盖实际选用的两个版本、切回结果、运行依赖及平台限制。[JSON 明细](switch-results.json)可用于复核每一步。下文的历史发版验证保留当时的测试范围。

## 0.1.2 · 一键安装实测

2026-12-30 在本地使用 [README 的两条一键安装命令](../README.md#一键安装)访问 GitHub。测试时 `main` 为 [77e86cb](https://github.com/fidelee/language-sum-manager/commit/77e86cb3216f4498ada30e154e5a59e2ea987bb0)，最新正式版为 [v0.1.2](https://github.com/fidelee/language-sum-manager/releases/tag/v0.1.2)。脚本、清单和安装包均从公开地址在线获取。安装后将可执行文件的 SHA-256 与本地保留的对应发行包核对。

| 运行环境 | 在线安装与复测 | 新终端结果 |
| --- | --- | --- |
| Debian 13.8 x64，QEMU 11.2.0 | 普通用户安装两次，自动选择 `x86_64-unknown-linux-gnu` | 每次重开交互和登录 Bash，均显示 `lsm 0.1.2`、`83 plugins` |
| Debian 13.8 ARM64，QEMU 11.2.0 | 普通用户安装两次，自动选择 `aarch64-unknown-linux-gnu` | 同上 |
| Windows x64 程序，Wine 11.0 | Windows 版 PowerShell 7.4.22 首装及重复安装，再用 7.7.1 安装一次，均选择 `x86_64-pc-windows-gnullvm` | 三次重开 PowerShell，`lsm` 均为 `Function`，显示 `lsm 0.1.2`、`83 plugins` |

Linux 使用 Debian 内核 6.12.117、Bash 5.2.37、curl 8.14.1 和标准用户启动文件。测试启用 `pipefail`，把 `TMPDIR` 指向挂载为 `noexec` 的 `/tmp` 下含空格的目录。每次安装后临时目录为空，`~/.bashrc` 中的初始化标记只有一处。分别用 `bash -ic` 和 `bash -lic` 检查命令解析和插件清单。

Windows 测试使用隔离的 Wine 用户。初次在没有控制台的进程中运行 PowerShell 时，命令未执行。启用 Wine 内置的 `mscoree` 并分配终端后，重新执行原命令。每次安装后用户 PATH 只包含一条安装目录记录，`$PROFILE` 只含一处初始化标记。另在该环境运行 [下载脚本测试](../tests/install_release_windows.ps1) 和 [安装器测试](../tests/install_windows.ps1)，下载流程 32 项、安装与配置 19 项、文件完整性 4 项均通过。

本次未运行原生 Windows、Windows ARM64 或 Windows PowerShell 5.1，也未逐一重装 83 个插件。`83 plugins` 表示清单可正常读取。

## 0.1.2 · 交互菜单与本地构建

2026-12-30 在 Apple Silicon Mac 上本地编译六个目标。用 Rust 1.101.0 执行 `cargo test --release --locked`，16 项通过。`cargo clippy --release --locked --all-targets -- -D warnings` 通过。发布前逐一核对二进制格式、架构与摘要。

| 目标 | 本次验证内容 |
| --- | --- |
| macOS ARM64 | 原生执行 18 项 CLI 和 14 项伪终端回归。另在隔离目录中通过菜单查询官方 Node.js 版本列表，得到 290 条本机可用记录，选中 `22.14.0` 按 `i`，下载并校验后运行 `lsm exec -- node --version` 得到 `v22.14.0` |
| macOS x64 | Rosetta 运行同一套 18 项 CLI 和 14 项伪终端回归，均通过 |
| Linux x64、ARM64 | 两个目标分别在本地 QEMU 启动的 Debian 13 中离线运行，核对二进制摘要、带空格路径安装、83 项目录、重定向、`exec`。通过串口终端输入 `rustup`、回车、右方向键，进入版本页，按 `Esc` 退出后确认终端属性还原。两目标最高 glibc 符号版本均为 2.28 |
| Windows x64 | Wine 11.0 下启动 `lsm.exe`，核对版本号、`plugins` 和无参数重定向的 83 项输出。未验证原生控制台按键 |
| Windows ARM64 | 静态核对 PE 架构、导入表与 SHA-256，未运行 |

`tests/tui.py` 通过本机回环服务提供测试插件。回归覆盖连续回车不安装、空结果、窄屏、粘贴、翻页、刷新时保留选择、项目锁损坏时浏览、校验失败、用户默认版本、项目锁和临时子终端。`r` 刷新后，即使上游插入更新版本，也会优先保留原来选中的版本号。

本轮没有重新实装所有 83 项。以下插件实装和旧版平台数据保留各自版本的验证范围。

# 0.1.1 验证记录

2026-12-30 在 Apple Silicon Mac 本地构建。macOS Intel 通过 Rosetta 运行，Linux 使用本地 QEMU 启动 Debian 内核，Windows x64 使用 Wine 11.0。未在原生 Windows、Intel Mac 实机或远程 CI 上执行。

## 71 个新增实装样本

[逐项记录](install-results.json)覆盖本轮的 71 个插件。每个插件至少选一个有上游发行包的平台。65 项在 macOS ARM64 上测试，2 项在 Linux x64 上测试，4 项在 Windows x64 兼容环境测试。另在 Linux ARM64 复测 UPX。加上上一轮的 12 项，83 个插件都有实装记录。平台与插件没有逐一做全组合测试。

| 检查范围 | 数量 | 结果 |
| --- | ---: | --- |
| `cli-smoke` | 68 | 安装后从受管路径运行版本、帮助或运行时探针，退出码为 0 |
| `installer-help` | 2 | Cygwin 和 MSYS2 官方安装器已实际下载、选中，运行 `--help` 成功，未部署完整子系统 |
| `partial-setup` | 1 | PortableGit 2.56.1.windows.2 完成解压。Wine/Rosetta 的 Bash 安装后子进程挂起，中止该子进程后 `lsm exec -- git --version` 成功。不能据此认定 Git Bash 初始化完整 |

实装从 0.1.0 开始，修复相关项使用 0.1.1 复测。记录中的 `lsm` 标明取证版本，箭头表示用旧版安装后在新版启动。`verified` 表示已校验发布摘要或 conda-forge 依赖摘要。没有上游摘要时仍可记录本次下载的哈希。14 项样本缺少可验证的发布者 SHA-256，严格模式 `--require-checksum` 会拒绝这类下载。输出为截取的片段，临时目录已替换为占位符。未测试全部语言的编译流程、图形界面、数据库服务或 Windows 提权功能。

- Flutter 3.50.4 直连首次超过旧测试的 720 秒上限。本地保存已下载的前段，分段下载其余字节，拼成 2,148,132,969 字节的原版 ZIP。与官方索引中的 SHA-256 匹配，再经只提供该文件的回环缓存执行实装。`flutter --version --no-version-check` 返回 3.50.4 和 Dart 3.14.4，卸载成功。未完整复测慢速直连。新版把 SDK 下载时限延长至 3600 秒。
- PyPy 原 conda 依赖无法求解，改用官方版本索引和校验表。8.1.1 安装通过。Garnet 2.2.15 使用 .NET SDK 10.0.405，单独的 .NET 11 不能代替所需的运行时。Java 组为 Gradle、Scala 和 Coursier 设置独立缓存。V 和 v-analyzer 需要按用户编号命名的临时目录。
- Crystal 1.22.3 的 macOS 包中，若干软链接目标的首字符被归档根名替换。对已确认的格式恢复目标后继续做边界和存在性检查。V 0.5.3 的 TCC 目录中跳过一个构建机绝对链接和三个目标不存在的 libtool 辅助链接，未测试所有 TCC 编译选项。其他越界和断链仍会导致安装失败。
- 修正 macOS VS Code 从 `Contents` 查找启动脚本的路径，让 gsudo 优先使用架构匹配的程序。Windows 解压时复制的符号链接目标也计入 12 GiB 上限。两个安装脚本均在执行前复核临时文件。Windows 额外修正盘符相对路径和已有文件替换。

## 六个平台与回归

[命令输出及二进制 SHA-256](platform-tests.txt)包含 QEMU 串口、Wine、Windows PowerShell、测试和文件头记录。下表按实测边界列出。

| 构建 | 验证 |
| --- | --- |
| macOS ARM64 | 原生运行，18 项 CLI 回归。源码安装器连续安装两次，仅写入一个临时 zsh 设置块 |
| macOS x64 | Rosetta 运行，18 项 CLI 回归 |
| Linux x64 | QEMU Debian，安装器重复执行、83 项目录、UPX 5.3.1 和 DMD 2.114.0 的安装、启动、冻结、恢复、卸载、拒绝被修改的安装文件 |
| Linux ARM64 | QEMU Debian，同样的安装器和 UPX 流程。Linux 两个二进制的最高 glibc 符号版本是 2.28。最小系统没有加载 shell 钩子，doctor 给出一项提醒 |
| Windows x64 | Wine 下实跑 Windows 版程序及四个插件入口。PowerShell 7.7.1 通过 19 项安装和 4 项完整性检查，后者的源码构建分支模拟 Cargo 输出。7.4.13 另跑过 15 项安装回归 |
| Windows ARM64 | 静态检查 PE32+、ARM64 机器类型、导入表和包内摘要。未启动程序或执行安装脚本 |

Rust 1.101.0，锁定 Cargo 依赖。Mac 使用 Apple 工具链，Linux 使用 cargo-zigbuild，Windows 使用 LLVM-MinGW。Windows 文件名标记实际编译目标 `gnullvm`，插件查询及存储清单使用 `msvc` 表示默认上游 SDK 平台。未在本次发布中进行 Windows 代码签名或 Apple 公证。

- `cargo fmt --check`、`cargo clippy --release --locked --all-targets -- -D warnings` 和 14 项 Rust 测试通过，其中一个用例逐个验证 83 项适配器。打包脚本的 3 项测试通过，6 个真实文件都匹配，30 个错误搭配被拒绝。
- [依赖审计](dependencies.json)使用 cargo-audit 0.23.0 和 [RustSec 快照](https://github.com/RustSec/advisory-db/tree/55fbfd28e673c42dbf029e5ad0271f8b8c68d22f)，511 项依赖无已知漏洞命中。astral-tokio-tar、chrono、humantime 有停止维护提示。审计结果不能排除未知漏洞或第三方软件本身的风险。
- [上游查询样本](plugin-checks.json)来自先前实际查询及本轮 PyPy 更新。它记录特定时点的候选 URL，实际安装时上游版本、GitHub 限流回退以及 conda 依赖求解结果可能改变。`tests/check_sources.py --fresh --links` 可重新检查。工作区 EVL 未提供适用的 Rust 非豁免证据适配器，结果来自实际构建及独立测试。

## 0.1.0 已有的 12 项实装

上一轮的[命令输出](test-results.txt)单独保留。本轮没有将这些样本重复计入 71 项。
| 插件 | 在 Mac ARM64 验证的结果 |
| --- | --- |
| fzf | 0.60.3 和 0.61.1 之间切换，按发布的校验文件验证 |
| python | 3.12.9 和 3.12.10，独立 conda 前缀，导入 ssl 并检查实际解释器路径 |
| node | 22.14.0，验证官方 SHASUMS256 清单 |
| lua | 5.4.7，通过 Rattler 选取依赖并安装 |
| rustup | `rustup-init --version` 返回 1.29.4，未用它修改用户的 Rust 环境 |
| bun | 1.5.0 |
| zig | 0.17.1 |
| ninja | 1.13.2 |
| fd | 10.5.2 |
| github-cli | `gh --version` 返回 2.108.0 |
| clojure | 1.12.8.1691，`clojure -Sdescribe` 能定位到安装目录与配置文件 |
| miniconda | 校验安装器的 SHA-256，`lsm setup miniconda` 完成后 `conda --version` 返回 26.10.0 |

## 兼容范围

- 对照 [VMR v0.8.7](https://github.com/gvcgo/version-manager/tree/v0.8.7)，lsm 使用 Rust 内置适配器和 JSON 扩展。暂未兼容任意 Lua 安装钩子、VMR 配置与锁文件，也没有将 Windows 版本切换写入系统注册表。`plugins -u` 用于清理元数据缓存。内置插件逻辑随 lsm 版本更新。
- GitHub 公开页回退可能只列出近期版本。`migrate --system` 不执行系统上发现的程序，因此导出 `@latest` 而非检测到的精确版本。PowerShell 切换目录后需执行 `lsm cdhook`。Fish 只检查了脚本生成，未在 Fish 终端运行。指定架构不受上游支持时会明确报错。
