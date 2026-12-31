use crate::{
    environment::shell,
    installer::install,
    plugins::registry,
    storage::state::{self, Store},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

fn call(store: &Store, p: &Value, write: bool) -> Result<Value> {
    let input = &p["arguments"];
    let arg = |key: &str| input[key].as_str().context("expected a string argument");
    let v = match p["name"].as_str().unwrap_or("") {
        "lsm_list_plugins" => {
            serde_json::to_value(registry::catalog(store)?.into_values().collect::<Vec<_>>())?
        }
        "lsm_search_versions" => {
            let tool = registry::lookup(store, arg("sdk")?, false)?;
            serde_json::to_value(
                tool.releases(store, false, registry::Target::host())?
                    .into_iter()
                    .take(100)
                    .collect::<Vec<_>>(),
            )?
        }
        "lsm_list_installed" => serde_json::to_value(store.all(None)?)?,
        "lsm_env" => serde_json::to_value(
            shell::Environment::collect(store)?
                .vars
                .iter()
                .map(|(k, v)| (k.clone(), v.to_string_lossy().into_owned()))
                .collect::<std::collections::BTreeMap<_, _>>(),
        )?,
        "lsm_freeze" => Value::String(install::freeze(store)?),
        "lsm_install" if write => {
            let spec = arg("spec")?;
            state::spec(spec)?;
            serde_json::to_value(install::activate(
                store,
                &[spec.to_owned()],
                &Default::default(),
            )?)?
        }
        "lsm_uninstall" if write => {
            let spec = arg("spec")?;
            ensure!(spec.contains('@'), "explicit version required");
            let (id, v) = state::spec(spec)?;
            serde_json::to_value(store.remove(id, v)?)?
        }
        _ => bail!("unknown or disabled tool"),
    };
    Ok(json!({"content":[{"type":"text","text":v.to_string()}]}))
}

fn handle(store: &Store, r: &Value, write: bool) -> Value {
    let id = &r["id"];
    let result = match r["method"].as_str().unwrap_or("") {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","serverInfo":{"name":"lsm","version":env!("CARGO_PKG_VERSION")},"capabilities":{"tools":{}}})
        }
        "ping" => json!({}),
        "tools/list" => {
            let mut tools = vec![];
            for (name, param, desc) in [
                ("lsm_list_plugins", "", "List available SDK plugins"),
                ("lsm_search_versions", "sdk", "Search versions of an SDK"),
                ("lsm_list_installed", "", "List installed versions"),
                ("lsm_env", "", "Show the selected environment"),
                ("lsm_freeze", "", "Return a restore file as text"),
                ("lsm_install", "spec", "Install and select tool@version"),
                ("lsm_uninstall", "spec", "Remove tool@version or tool@all"),
            ] {
                if param == "spec" && !write {
                    continue;
                }
                let schema = if param.is_empty() {
                    json!({"type":"object","properties":{}})
                } else {
                    json!({"type":"object","properties":{(param):{"type":"string"}},"required":[param]})
                };
                tools.push(json!({"name":name,"description":desc,"inputSchema":schema}));
            }
            json!({"tools":tools})
        }
        "tools/call" => call(store, &r["params"], write).unwrap_or_else(
            |e| json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]}),
        ),
        _ => {
            return json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}});
        }
    };
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
pub fn serve(store: &Store, write: bool) -> Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = String::new();
        let n = (&mut input).take(1024 * 1024 + 1).read_line(&mut line)?;
        if n == 0 {
            break;
        }
        ensure!(n <= 1024 * 1024, "MCP frame too large");
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(r) if r.get("id").is_none() => continue,
            Ok(r) => handle(store, &r, write),
            Err(_) => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            }
        };
        writeln!(output, "{response}")?;
        output.flush()?;
    }
    Ok(())
}
