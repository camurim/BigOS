use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::kernel::scripting::{create_sandboxed_lua, install_instruction_timeout};

pub const MAX_BASIC_STEPS: usize = 1000;

/// Resultado da compilação/transpilação de BigBASIC para Lua.
#[derive(Debug, Clone)]
pub struct CompiledBasic {
    pub lua_source: String,
    pub line_count: usize,
}

/// Resultado da execução de um programa BigBASIC sobre uma fila de entrada.
#[derive(Debug, Clone)]
pub struct BasicRunResult {
    pub output: Vec<i32>,
    pub steps_used: usize,
    pub lines_used: usize,
}

#[derive(Debug, Clone)]
enum BasicStmt {
    ReadInput(String),
    Assign {
        var: String,
        expr: String,
    },
    IfGoto {
        lhs: String,
        op: String,
        rhs: String,
        target: u32,
    },
    Goto(u32),
    SendOutput(String),
    End,
}

/// Transpila código **BigBASIC** (números de linha + comandos em PT/EN) para código **Lua** seguro.
/// Retorna mensagens de erro amigáveis indicando o número da linha em BigBASIC.
pub fn transpile_big_basic(source: &str) -> Result<CompiledBasic, String> {
    let mut parsed_lines: BTreeMap<u32, BasicStmt> = BTreeMap::new();

    for (raw_idx, raw_line) in source.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('\'') {
            continue;
        }
        // Comentário sem número de linha
        if trimmed.to_uppercase().starts_with("REM ") || trimmed.eq_ignore_ascii_case("REM") {
            continue;
        }

        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let line_num_str = parts.next().unwrap_or("");
        let line_num: u32 = line_num_str.parse().map_err(|_| {
            format!(
                "Erro na linha fisica {}: Toda instrucao BigBASIC deve comecar com um numero de linha (ex: 10 LER X).",
                raw_idx + 1
            )
        })?;

        if parsed_lines.contains_key(&line_num) {
            return Err(format!(
                "Erro na linha {line_num}: Numero de linha duplicado."
            ));
        }

        let rest = parts.next().unwrap_or("").trim();
        if rest.is_empty() || rest.starts_with('\'') {
            continue;
        }
        // Remove comentário inline iniciado por '
        let code = rest.split('\'').next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }

        let upper = code.to_uppercase();
        if upper == "REM" || upper.starts_with("REM ") {
            continue;
        }

        let stmt = parse_basic_stmt(line_num, code)?;
        parsed_lines.insert(line_num, stmt);
    }

    if parsed_lines.is_empty() {
        return Err("Programa vazio: adicione instrucoes numeradas (ex: 10 LER X).".to_string());
    }

    // Valida todos os alvos de IRPARA / GOTO
    let valid_lines: HashSet<u32> = parsed_lines.keys().copied().collect();
    for (&line_num, stmt) in &parsed_lines {
        match stmt {
            BasicStmt::Goto(target) | BasicStmt::IfGoto { target, .. } => {
                if !valid_lines.contains(target) {
                    return Err(format!(
                        "Erro na linha {line_num}: Linha de destino {target} nao existe."
                    ));
                }
            }
            _ => {}
        }
    }

    // Gera Lua estruturado com dispatch por número de linha e proteção de loop infinito
    let ordered: Vec<u32> = parsed_lines.keys().copied().collect();
    let mut lua = String::new();
    lua.push_str("local __vars = {}\n");
    lua.push_str("local function __get(k) return __vars[k] or 0 end\n");
    lua.push_str(&format!("local __pc = {}\n", ordered[0]));
    lua.push_str("local __steps = 0\n");
    lua.push_str("while __pc ~= nil do\n");
    lua.push_str("  __steps = __steps + 1\n");
    lua.push_str(&format!(
        "  if __steps > {MAX_BASIC_STEPS} then error(\"BIGBASIC_TIMEOUT\") end\n"
    ));

    for (idx, &line_num) in ordered.iter().enumerate() {
        let next_pc = ordered
            .get(idx + 1)
            .map(|n| n.to_string())
            .unwrap_or_else(|| "nil".to_string());
        let branch = if idx == 0 { "if" } else { "elseif" };
        lua.push_str(&format!("  {branch} __pc == {line_num} then\n"));

        match &parsed_lines[&line_num] {
            BasicStmt::ReadInput(var) => {
                lua.push_str("    local __v = __in()\n");
                lua.push_str("    if __v == nil then break end\n");
                lua.push_str(&format!("    __vars[\"{var}\"] = __v\n"));
                lua.push_str(&format!("    __pc = {next_pc}\n"));
            }
            BasicStmt::Assign { var, expr } => {
                lua.push_str(&format!("    __vars[\"{var}\"] = math.floor({expr})\n"));
                lua.push_str(&format!("    __pc = {next_pc}\n"));
            }
            BasicStmt::IfGoto {
                lhs,
                op,
                rhs,
                target,
            } => {
                lua.push_str(&format!(
                    "    if ({lhs}) {op} ({rhs}) then __pc = {target} else __pc = {next_pc} end\n"
                ));
            }
            BasicStmt::Goto(target) => {
                lua.push_str(&format!("    __pc = {target}\n"));
            }
            BasicStmt::SendOutput(expr) => {
                lua.push_str(&format!("    __out(math.floor({expr}))\n"));
                lua.push_str(&format!("    __pc = {next_pc}\n"));
            }
            BasicStmt::End => {
                lua.push_str("    __pc = nil\n");
            }
        }
    }

    lua.push_str("  else\n    break\n  end\nend\nreturn __steps\n");

    Ok(CompiledBasic {
        lua_source: lua,
        line_count: ordered.len(),
    })
}

/// Executa código **BigBASIC** dentro da VM Lua sandboxed do BigOS.
pub fn run_big_basic(source: &str, input_stream: &[i32]) -> Result<BasicRunResult, String> {
    let compiled = transpile_big_basic(source)?;
    let lua = create_sandboxed_lua()?;
    install_instruction_timeout(&lua, 30_000)?;

    let inputs = Arc::new(Mutex::new((input_stream.to_vec(), 0usize)));
    let outputs = Arc::new(Mutex::new(Vec::<i32>::new()));

    {
        let in_ref = Arc::clone(&inputs);
        let f = lua
            .create_function(move |_, ()| {
                let mut guard = in_ref.lock().unwrap();
                if guard.1 < guard.0.len() {
                    let v = guard.0[guard.1];
                    guard.1 += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            })
            .map_err(|_| "Erro interno ao preparar entrada IN.".to_string())?;
        lua.globals()
            .set("__in", f)
            .map_err(|_| "Erro interno ao expor __in.".to_string())?;
    }

    {
        let out_ref = Arc::clone(&outputs);
        let f = lua
            .create_function(move |_, val: i32| {
                out_ref.lock().unwrap().push(val);
                Ok(())
            })
            .map_err(|_| "Erro interno ao preparar saida OUT.".to_string())?;
        lua.globals()
            .set("__out", f)
            .map_err(|_| "Erro interno ao expor __out.".to_string())?;
    }

    let steps_used: usize = lua
        .load(&compiled.lua_source)
        .set_name("bigbasic_program")
        .eval()
        .map_err(|err| {
            let msg = err.to_string();
            if msg.contains("BIGBASIC_TIMEOUT") || msg.contains("BIGOS_LUA_TIMEOUT") {
                format!(
                    "TIMEOUT DE CICLO: Loop infinito detectado no BigBASIC (limite de {MAX_BASIC_STEPS} passos)."
                )
            } else {
                "Erro de execucao no programa BigBASIC (verifique divisao por zero ou expressoes invalidas)."
                    .to_string()
            }
        })?;

    let output = outputs.lock().unwrap().clone();
    Ok(BasicRunResult {
        output,
        steps_used,
        lines_used: compiled.line_count,
    })
}

fn parse_basic_stmt(line_num: u32, code: &str) -> Result<BasicStmt, String> {
    let upper = code.to_uppercase();

    // FIM / END
    if upper == "FIM" || upper == "END" {
        return Ok(BasicStmt::End);
    }

    // LER X / INPUT X / READ X
    if let Some(arg) = strip_keyword(code, &["LER", "INPUT", "READ"]) {
        let var = validate_ident(arg.trim(), line_num)?;
        return Ok(BasicStmt::ReadInput(var));
    }

    // ENVIAR <expr> / PRINT <expr> / OUT <expr>
    if let Some(arg) = strip_keyword(code, &["ENVIAR", "PRINT", "OUT"]) {
        let expr = compile_expr(arg.trim(), line_num)?;
        return Ok(BasicStmt::SendOutput(expr));
    }

    // IRPARA <linha> / GOTO <linha>
    if let Some(arg) = strip_keyword(code, &["IRPARA", "GOTO"]) {
        let target: u32 = arg.trim().parse().map_err(|_| {
            format!(
                "Erro na linha {line_num}: Comando 'IRPARA'/'GOTO' espera um numero de linha valido."
            )
        })?;
        return Ok(BasicStmt::Goto(target));
    }

    // SE <cond> ENTAO IRPARA <linha> / IF <cond> THEN GOTO <linha>
    if let Some(rest) = strip_keyword(code, &["SE", "IF"]) {
        let rest_upper = rest.to_uppercase();
        let (then_pos, then_len) = if let Some(p) = find_word(&rest_upper, "ENTAO") {
            (p, 5)
        } else if let Some(p) = find_word(&rest_upper, "THEN") {
            (p, 4)
        } else {
            return Err(format!(
                "Erro na linha {line_num}: Comando 'SE' precisa de 'ENTAO' (ex: SE X > 10 ENTAO IRPARA 50)."
            ));
        };

        let cond_part = rest[..then_pos].trim();
        let action_part = rest[then_pos + then_len..].trim();

        let (lhs_raw, op_lua, rhs_raw) = split_comparison(cond_part, line_num)?;
        let lhs = compile_expr(lhs_raw, line_num)?;
        let rhs = compile_expr(rhs_raw, line_num)?;

        let target_str = strip_keyword(action_part, &["IRPARA", "GOTO"])
            .unwrap_or(action_part)
            .trim();
        let target: u32 = target_str.parse().map_err(|_| {
            format!(
                "Erro na linha {line_num}: Apos 'ENTAO', informe 'IRPARA <numero>' (ex: ENTAO IRPARA 50)."
            )
        })?;

        return Ok(BasicStmt::IfGoto {
            lhs,
            op: op_lua.to_string(),
            rhs,
            target,
        });
    }

    // LET X = <expr> ou atribuicao direta X = <expr>
    let assign_part = strip_keyword(code, &["LET"]).unwrap_or(code);
    if let Some(eq_pos) = assign_part.find('=') {
        let lhs_var = validate_ident(assign_part[..eq_pos].trim(), line_num)?;
        let rhs_raw = assign_part[eq_pos + 1..].trim();
        if rhs_raw.is_empty() {
            return Err(format!(
                "Erro na linha {line_num}: Falta a expressao apos '='."
            ));
        }
        let expr = compile_expr(rhs_raw, line_num)?;
        return Ok(BasicStmt::Assign { var: lhs_var, expr });
    }

    Err(format!(
        "Erro na linha {line_num}: Comando desconhecido '{code}'."
    ))
}

fn strip_keyword<'a>(input: &'a str, keywords: &[&str]) -> Option<&'a str> {
    let trimmed = input.trim();
    let upper = trimmed.to_uppercase();
    for kw in keywords {
        if upper.starts_with(kw) {
            let rest = &trimmed[kw.len()..];
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return Some(rest.trim());
            }
        }
    }
    None
}

fn find_word(haystack_upper: &str, word: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(rel) = haystack_upper[start..].find(word) {
        let pos = start + rel;
        let before_ok = pos == 0
            || haystack_upper[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_ascii_alphanumeric() && c != '_');
        let after_pos = pos + word.len();
        let after_ok = after_pos >= haystack_upper.len()
            || haystack_upper[after_pos..]
                .chars()
                .next()
                .is_some_and(|c| !c.is_ascii_alphanumeric() && c != '_');
        if before_ok && after_ok {
            return Some(pos);
        }
        start = pos + 1;
    }
    None
}

fn split_comparison(cond: &str, line_num: u32) -> Result<(&str, &'static str, &str), String> {
    for (sym, lua_op) in [
        ("<>", "~="),
        ("!=", "~="),
        (">=", ">="),
        ("<=", "<="),
        ("==", "=="),
        ("=", "=="),
        (">", ">"),
        ("<", "<"),
    ] {
        if let Some(pos) = cond.find(sym) {
            let lhs = cond[..pos].trim();
            let rhs = cond[pos + sym.len()..].trim();
            if lhs.is_empty() || rhs.is_empty() {
                return Err(format!(
                    "Erro na linha {line_num}: Comparacao incompleta em 'SE'."
                ));
            }
            return Ok((lhs, lua_op, rhs));
        }
    }
    Err(format!(
        "Erro na linha {line_num}: Falta operador de comparacao (=, <>, >, <, >=, <=) em 'SE'."
    ))
}

fn validate_ident(name: &str, line_num: u32) -> Result<String, String> {
    if name.is_empty() {
        return Err(format!("Erro na linha {line_num}: Nome de variavel ausente."));
    }
    let mut chars = name.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !first_ok || !rest_ok {
        return Err(format!(
            "Erro na linha {line_num}: Nome de variavel invalido '{name}'."
        ));
    }
    Ok(name.to_uppercase())
}

/// Valida e traduz uma expressão aritmética BigBASIC (`X + 7`, `(A + B) * 2`) em Lua seguro.
fn compile_expr(raw: &str, line_num: u32) -> Result<String, String> {
    let mut out = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut paren_depth: i32 = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            out.push_str(&num);
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect::<String>().to_uppercase();
            out.push_str(&format!("__get(\"{ident}\")"));
        } else if matches!(c, '+' | '-' | '*' | '/') {
            out.push(' ');
            out.push(c);
            out.push(' ');
            i += 1;
        } else if c == '(' {
            paren_depth += 1;
            out.push('(');
            i += 1;
        } else if c == ')' {
            paren_depth -= 1;
            if paren_depth < 0 {
                return Err(format!(
                    "Erro na linha {line_num}: Parentese ')' sem abertura correspondente."
                ));
            }
            out.push(')');
            i += 1;
        } else {
            return Err(format!(
                "Erro na linha {line_num}: Caractere nao suportado '{c}' na expressao."
            ));
        }
    }

    if paren_depth != 0 {
        return Err(format!(
            "Erro na linha {line_num}: Parenteses desbalanceados na expressao."
        ));
    }
    if out.trim().is_empty() {
        return Err(format!("Erro na linha {line_num}: Expressao vazia."));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpiles_and_solves_basic_01_decodificador() {
        let code = r#"
            10 LER X
            20 LET X = X + 7
            30 ENVIAR X
            40 IRPARA 10
        "#;
        let res = run_big_basic(code, &[3, 10, -2, 18, 0]).unwrap();
        assert_eq!(res.output, vec![10, 17, 5, 25, 7]);
        assert_eq!(res.lines_used, 4);
    }

    #[test]
    fn reports_friendly_syntax_error_with_basic_line_number() {
        let code = "10 LER X\n30 SE X > 20 IRPARA 50\n50 FIM\n";
        let err = transpile_big_basic(code).unwrap_err();
        assert!(err.contains("Erro na linha 30"));
        assert!(err.contains("ENTAO"));
    }

    #[test]
    fn detects_infinite_loop_in_big_basic() {
        let code = "10 X = 1\n20 IRPARA 10\n";
        let err = run_big_basic(code, &[]).unwrap_err();
        assert!(err.contains("Loop infinito"));
    }
}
