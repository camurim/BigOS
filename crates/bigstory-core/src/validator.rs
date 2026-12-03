use mlua::{Function, HookTriggers, Lua, LuaOptions, MultiValue, StdLib, Value, VmState};

use crate::manifest::BigOsManifest;

const VALIDATOR_MAX_INSTRUCTIONS: u32 = 50_000;

/// Valida sintaxe e registro de callbacks de um script Lua de mod do BigOS
/// usando o manifesto padrão embutido em um ambiente Lua 5.4 sandboxed.
pub fn validate_lua_syntax(code: &str) -> Result<(), String> {
    let manifest = BigOsManifest::embedded_default();
    validate_lua_syntax_with_manifest(code, &manifest)
}

/// Valida sintaxe, ausência de APIs proibidas (`os`, `io`, `require`, `debug`)
/// e compatibilidade com as funções `bigos.*` do `manifest` fornecido.
pub fn validate_lua_syntax_with_manifest(
    code: &str,
    manifest: &BigOsManifest,
) -> Result<(), String> {
    if code.trim().is_empty() {
        return Err("Codigo Lua vazio.".to_string());
    }

    let safe_libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
    let lua = Lua::new_with(safe_libs, LuaOptions::default())
        .map_err(|e| format!("Falha ao iniciar sandbox Lua 5.4: {e}"))?;

    // Proteção contra loop infinito em tempo de carregamento do mod
    let triggers = HookTriggers::new().every_nth_instruction(VALIDATOR_MAX_INSTRUCTIONS);
    lua.set_hook(triggers, |_, _| {
        Err(mlua::Error::RuntimeError(
            "BIGSTORY_VALIDATION_TIMEOUT".to_string(),
        ))
        .map(|_: ()| VmState::Continue)
    })
    .map_err(|e| format!("Falha ao instalar hook de timeout no validador: {e}"))?;

    // Monta tabela `bigos` com stubs/mocks para todas as funções do manifesto
    let bigos_tbl = lua
        .create_table()
        .map_err(|e| format!("Erro criando tabela stub bigos: {e}"))?;

    for func in &manifest.lua_api {
        let name = func.name.as_str();
        let ret = func.returns.as_str();

        if name == "on_event" {
            let stub = lua
                .create_function(|_, (ev_name, _cb): (String, Function)| {
                    if ev_name.trim().is_empty() {
                        return Err(mlua::Error::RuntimeError(
                            "bigos.on_event requer um nome de evento nao vazio.".to_string(),
                        ));
                    }
                    Ok(())
                })
                .map_err(|e| format!("Erro criando stub bigos.on_event: {e}"))?;
            bigos_tbl
                .set("on_event", stub)
                .map_err(|e| format!("Erro registrando stub bigos.on_event: {e}"))?;
        } else if ret == "boolean" {
            let stub = lua
                .create_function(|_, _: MultiValue| Ok(false))
                .map_err(|e| format!("Erro criando stub booleano bigos.{name}: {e}"))?;
            bigos_tbl
                .set(name, stub)
                .map_err(|e| format!("Erro registrando stub bigos.{name}: {e}"))?;
        } else if ret == "number" {
            let stub = lua
                .create_function(|_, _: MultiValue| Ok(0_i64))
                .map_err(|e| format!("Erro criando stub numerico bigos.{name}: {e}"))?;
            bigos_tbl
                .set(name, stub)
                .map_err(|e| format!("Erro registrando stub bigos.{name}: {e}"))?;
        } else {
            let stub = lua
                .create_function(|_, _: MultiValue| Ok(()))
                .map_err(|e| format!("Erro criando stub bigos.{name}: {e}"))?;
            bigos_tbl
                .set(name, stub)
                .map_err(|e| format!("Erro registrando stub bigos.{name}: {e}"))?;
        }
    }

    // Metatable rigorosa: acusa imediatamente se o script tentar chamar uma função inexistente em `bigos.*`
    let mt = lua
        .create_table()
        .map_err(|e| format!("Erro criando metatable de bigos: {e}"))?;
    let index_guard = lua
        .create_function(|_, (_tbl, key): (Value, String)| -> mlua::Result<Value> {
            Err(mlua::Error::RuntimeError(format!(
                "Funcao inexistente no contrato do BigOS: 'bigos.{key}'"
            )))
        })
        .map_err(|e| format!("Erro criando __index guard: {e}"))?;
    mt.set("__index", index_guard)
        .map_err(|e| format!("Erro configurando __index: {e}"))?;
    bigos_tbl
        .set_metatable(Some(mt))
        .map_err(|e| format!("Erro anexando metatable em bigos: {e}"))?;

    lua.globals()
        .set("bigos", bigos_tbl)
        .map_err(|e| format!("Erro expondo global bigos: {e}"))?;

    // Executa o chunk para validar sintaxe e registro de callbacks no nível superior
    lua.load(code)
        .set_name("bigstory_generated_mod.lua")
        .exec()
        .map_err(|err| {
            let msg = err.to_string();
            if msg.contains("BIGSTORY_VALIDATION_TIMEOUT") {
                "Erro de validacao: loop infinito detectado durante o carregamento do script Lua."
                    .to_string()
            } else {
                format!("Erro de sintaxe/validacao Lua: {msg}")
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_valid_bigos_mod_script() {
        let code = r#"
            local iniciado = false
            bigos.log("[MOD] Teste BigStory")
            bigos.on_event("EmailRead", function(data)
                if data.id == "op_zero_01" and not iniciado then
                    iniciado = true
                    bigos.big_say("Recebido!", "Sarcastico")
                    bigos.open_dev_challenge("asm_01_filtro_modem")
                end
            end)
        "#;
        assert!(validate_lua_syntax(code).is_ok());
    }

    #[test]
    fn rejects_syntax_error_and_invented_bigos_api() {
        let bad_syntax = "bigos.on_event('SystemBooted', function(data)\n  local x = \nend)";
        assert!(validate_lua_syntax(bad_syntax).is_err());

        let invented_api = "bigos.open_skype_call('chefe')";
        let err = validate_lua_syntax(invented_api).unwrap_err();
        assert!(err.contains("bigos.open_skype_call"));
    }

    #[test]
    fn rejects_forbidden_os_or_io_calls() {
        let dangerous = "os.execute('rm -rf /')";
        assert!(validate_lua_syntax(dangerous).is_err());
    }
}
