-- Mod de exemplo do BigOS: Evento Narrativo de Boas-Vindas
-- Coloque arquivos .lua na pasta ./mods/ para criar missoes, dialogos e eventos
-- sem precisar recompilar o binario Rust do BigOS.

local missao_iniciada = false
local segredo_concluido = false

bigos.log("[MOD] evento_boas_vindas.lua ativo — aguardando sinal do usuario...")

bigos.on_event("CommandExecuted", function(data)
    if data.command == "neofetch" and not missao_iniciada then
        missao_iniciada = true

        bigos.vfs_write(
            "/home/usuario/mensagem_misteriosa.txt",
            "=== TRANSMISSAO INTERCEPTADA // CANAL 09 ===\n\n" ..
            "Operador,\n\n" ..
            "Seu diagnostico 'neofetch' acabou de acionar um gatilho antigo\n" ..
            "escondido no BigKernel.\n\n" ..
            "OBJETIVO #1:\n" ..
            "Descubra o que a engenharia selou em /sys/.segredo.\n" ..
            "Dica: use 'ls -a /sys' e procure o codinome em /sys/bigos.conf.\n\n" ..
            "-- Contato Anonimo (via mods/evento_boas_vindas.lua)\n"
        )

        bigos.big_say(
            "Ei! Por que apareceu um arquivo 'mensagem_misteriosa.txt' na sua pasta /home/usuario depois do neofetch?! Eu NAO autorizei esse mod!",
            "Irritado"
        )

        bigos.alert(
            "ALERTA DO SISTEMA // TRANSMISSAO",
            "Um novo arquivo foi gravado em:\n/home/usuario/mensagem_misteriosa.txt\n\nAbra-o no Explorador de Arquivos ou com 'cat mensagem_misteriosa.txt' no Terminal."
        )
    end
end)

bigos.on_event("FileUnlocked", function(data)
    if data.path == "/sys/.segredo" and not segredo_concluido then
        segredo_concluido = true

        bigos.vfs_write(
            "/home/usuario/missao_concluida.txt",
            "=== MISSAO #1 CONCLUIDA ===\n\n" ..
            "Voce desbloqueou /sys/.segredo e provou que a arquitetura\n" ..
            "de scripting Lua do BigOS esta operando 100%.\n"
        )

        bigos.alert(
            "MISSAO #1 CONCLUIDA",
            "Parabens! Voce quebrou a trava de /sys/.segredo.\nUm comprovante foi salvo em /home/usuario/missao_concluida.txt."
        )
    end
end)
