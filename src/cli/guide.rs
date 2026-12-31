//! Compact root help. Subcommand options are still rendered by clap.
use std::io::{self, IsTerminal};

const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "工具与版本",
        &[
            ("show  S", "列出支持的工具及官网"),
            ("search  s", "查版本       lsm s node"),
            ("use  u / h / install", "安装或切换   lsm u node@22.14.0"),
            ("local  l", "查看或切换本地版本  lsm l node"),
            ("installed-sdks  in", "列出已安装的工具名"),
            ("installed-info  ii / list", "汇总各工具的已安装版本"),
            (
                "uninstall  uni / r / remove",
                "卸载版本     lsm r node@22.14.0",
            ),
            ("setup", "运行工具自带的初始化步骤"),
            ("exec", "运行命令     lsm exec -- node -v"),
        ],
    ),
    (
        "项目与会话",
        &[
            ("use -l / -s / -E", "锁定到项目 / 临时会话 / 加载项目锁"),
            (
                "is-session-mode  ism / session-mode",
                "检查是否处于临时会话",
            ),
            ("nested-sessions  ns / nested", "切换是否允许嵌套会话"),
            ("session  se", "显示会话中的版本设置"),
            ("cdhook", "检查项目锁和缺失版本"),
            ("export [文件]", "导出所有版本和当前选择"),
            ("import [文件]", "安装并恢复选择，可用 --dry-run 预览"),
            ("freeze  fz", "导出纯文本版本清单"),
            ("migrate", "从 asdf、vfox 或系统迁移"),
        ],
    ),
    (
        "下载设置",
        &[
            ("set-proxy  sp", "设置正向代理，off 关闭"),
            ("set-reverse-proxy  sr / srp", "设置反向代理，off 关闭"),
            ("set-download-threads  sdt / st", "并发下载数   lsm st 4"),
            ("toggle-customed-mirrors  tm / tcm", "启用或关闭自定义镜像"),
        ],
    ),
    (
        "安装与维护",
        &[
            ("update", "更新管理器   lsm update"),
            ("version  v", "显示版本"),
            ("install-self  i / is", "安装 lsm 本身"),
            ("uninstall-self  Uins", "卸载 lsm 和受管版本"),
            ("init / env", "输出 Shell 初始化脚本 / 环境变量"),
            ("add-completions  ac", "将命令补全写入 Shell 配置"),
            ("completion", "生成补全脚本"),
            ("plugins / template", "插件清单 / 自定义插件模板"),
            ("doctor / mcp", "诊断环境 / 启动 MCP 服务"),
        ],
    ),
];

pub fn overview() -> String {
    let tty = io::stdout().is_terminal();
    let color = tty
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").as_deref() != Ok("dumb");
    let (gold, orange, cyan, end) = if color {
        ("\x1b[93m", "\x1b[38;5;208m", "\x1b[96m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };
    let narrow = tty && crossterm::terminal::size().is_ok_and(|(w, _)| w < 76);
    let mut text = format!(
        "{cyan}Language Sum Manager  v{}{end}\nUsage: lsm [COMMAND] [OPTIONS]\n直接运行 lsm 打开菜单。用 lsm help <命令> 查看参数。\n",
        env!("CARGO_PKG_VERSION")
    );
    for (group, rows) in GROUPS {
        text.push_str(&format!("\n{gold}----------- {group} -----------{end}\n"));
        for (key, description) in *rows {
            if narrow {
                text.push_str(&format!("{orange}➜ {key}{end}\n    {description}\n"));
            } else {
                text.push_str(&format!("{orange}➜ {key:35}{end}  {description}\n"));
            }
        }
    }
    text.push_str(
        "\n-h, --help     -V, --version\nhttps://github.com/fidelee/language-sum-manager#readme\n",
    );
    text
}
