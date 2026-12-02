---
trigger: always_on
---

# Regra do Projeto BigOS — Documentação da API Lua (`docs/LUA_API.md`)

Sempre que uma nova aplicação, ferramenta, função `bigos.*` / `game.*` / `music.*` / `form.*`, ou evento do `EventBus` conectado à engine narrativa do BigOS for adicionado ou modificado:

1. **Atualize obrigatoriamente `docs/LUA_API.md`** na mesma entrega, contemplando:
   - Sumário e tabela de aplicativos integrados / persistência no VFS (`/sys/*.json`) na Seção 1.
   - Assinaturas, parâmetros e exemplos de código das novas funções na Seção 2 (ou seção dedicada ao runtime, como `BigArcade`, `BigAmp 97`, `BigDev Studio`).
   - Novos ou alterados eventos no Catálogo Completo de Eventos do `EventBus` (Seção 3).
   - Exemplo prático de integração narrativa quando introduzir um novo subsistema ou fluxo.
2. Mantenha a documentação consistente com o código real em `src/kernel/scripting.rs` e `src/kernel/events.rs`.
