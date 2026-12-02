-- Mod de exemplo do BigOS: Arco Narrativo via BigMail + Terminal
-- Coloque arquivos .lua na pasta ./mods/ para criar missoes, dialogos e e-mails
-- dinamicos sem precisar recompilar o binario Rust do BigOS.

local missao_neofetch_disparada = false
local resposta_op_zero_agendada = false
local segredo_concluido = false

bigos.log("[MOD] evento_boas_vindas.lua ativo — monitorando BigMail e Terminal...")

local function agendar_segunda_mensagem_op_zero(motivo)
    if resposta_op_zero_agendada then
        return
    end
    resposta_op_zero_agendada = true

    bigos.log("[MOD] Agendando resposta de Operador Zero (" .. motivo .. ") em 4s...")
    bigos.schedule_email(4.0, {
        id = "op_zero_02",
        sender_name = "Operador Zero",
        sender_address = "op.zero@bigodecorp.intranet",
        subject = "RE: Acesso ao nucleo — chave de desbloqueio em anexo",
        timestamp = "14/10/1997 10:04",
        starred = true,
        body = "Otimo. Sabia que podia contar com voce.\n\n" ..
            "Acabei de anexar o arquivo 'decodificador_sys.txt'. Extraia para o VFS\n" ..
            "e siga o passo a passo no Terminal antes que o Big limpe o log.\n\n" ..
            "Boa sorte, Operador.\n-- Op. Zero",
        attachments = {
            {
                filename = "decodificador_sys.txt",
                vfs_path = "/home/usuario/downloads/decodificador_sys.txt",
                mime_hint = "text/plain",
                content = "=== DECODIFICADOR DE EMERGENCIA // CANAL 09 ===\n\n" ..
                    "Passo 1: Abra o Terminal (bigsh).\n" ..
                    "Passo 2: Execute: ls -a /sys\n" ..
                    "Passo 3: Destrave o arquivo selado com:\n" ..
                    "         unlock /sys/.segredo bigos95\n" ..
                    "Passo 4: Leia o conteudo com:\n" ..
                    "         cat /sys/.segredo\n"
            }
        },
        reply_options = {
            {
                choice_id = "op_zero_02_ok",
                tone = "Educado",
                label = "Confirmar recebimento do decodificador",
                reply_body = "Decodificador recebido! Indo para o Terminal agora."
            },
            {
                choice_id = "op_zero_02_sarcastico",
                tone = "Sarcastico",
                label = "Agradecer pela senha nada secreta",
                reply_body = "'bigos95'? A seguranca da Bigode Corp. realmente merece um premio."
            }
        }
    })
end

-- Mini-arco BigMail: ler ou responder o e-mail suspeito inicial agenda o segundo e-mail com pista
bigos.on_event("EmailRead", function(data)
    if data.id == "op_zero_01" then
        agendar_segunda_mensagem_op_zero("leitura de op_zero_01")
    end
end)

bigos.on_event("EmailReplied", function(data)
    if data.id == "op_zero_01" then
        agendar_segunda_mensagem_op_zero("resposta " .. tostring(data.choice_id))
    end
end)

-- Gatilho de Terminal: neofetch cria arquivo misterioso e dispara alerta retrô
bigos.on_event("CommandExecuted", function(data)
    if data.command == "neofetch" and not missao_neofetch_disparada then
        missao_neofetch_disparada = true

        bigos.vfs_write(
            "/home/usuario/mensagem_misteriosa.txt",
            "=== TRANSMISSAO INTERCEPTADA // CANAL 09 ===\n\n" ..
            "Operador,\n\n" ..
            "Seu diagnostico 'neofetch' acabou de acionar um gatilho antigo\n" ..
            "escondido no BigKernel.\n\n" ..
            "Abra o BigMail e leia a mensagem de 'Operador Zero' para continuar.\n"
        )

        bigos.big_say(
            "Ei! Por que apareceu 'mensagem_misteriosa.txt' na sua pasta depois do neofetch?! Eu NAO autorizei esse mod!",
            "Irritado"
        )

        bigos.alert(
            "ALERTA DO SISTEMA // TRANSMISSAO",
            "Um novo arquivo foi gravado em:\n/home/usuario/mensagem_misteriosa.txt\n\nVerifique tambem sua Caixa de Entrada no BigMail."
        )
    end
end)

-- Conclusão do arco: destravar /sys/.segredo
bigos.on_event("FileUnlocked", function(data)
    if data.path == "/sys/.segredo" and not segredo_concluido then
        segredo_concluido = true

        bigos.vfs_write(
            "/home/usuario/missao_concluida.txt",
            "=== MISSAO #1 CONCLUIDA ===\n\n" ..
            "Voce seguiu as pistas do BigMail, usou o Terminal e desbloqueou /sys/.segredo.\n"
        )

        bigos.alert(
            "MISSAO #1 CONCLUIDA",
            "Parabens! Voce quebrou a trava de /sys/.segredo.\nUm comprovante foi salvo em /home/usuario/missao_concluida.txt."
        )
    end
end)
