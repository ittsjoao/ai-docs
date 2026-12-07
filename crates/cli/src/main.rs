//! Binário chamado pelo agente: `pops-cli py <script> [args] | baixar <url> <arquivo> |
//! tamanho <arquivo> | tarjar <print> <x,y,w,h>...`.
use pops_cli::{run, CliEnv};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            println!("erro: pasta atual inacessível: {e}");
            std::process::exit(1);
        }
    };
    let env = CliEnv {
        python: std::env::var_os("POPS_PYTHON").map(Into::into),
        skill_dir: std::env::var_os("POPS_SKILL_DIR").map(Into::into),
        cwd,
    };
    let (code, out) = run(&args, &env);
    println!("{out}");
    std::process::exit(code);
}
