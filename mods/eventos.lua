-- Mod de exemplo do BigOS: Arco Narrativo via BigMail + Terminal
-- Coloque arquivos .lua na pasta ./mods/ para criar missoes, dialogos e e-mails
-- dinamicos sem precisar recompilar o binario Rust do BigOS.

local missao_neofetch_disparada = false
local resposta_op_zero_agendada = false
local segredo_concluido = false
local anomalia_av_disparada = false
local anomalia_av_curada = false
local sobrecarga_bww_disparada = false
local sobrecarga_bww_resolvida = false
local sinal_audio_decodificado = false
local desafio_mod_lancado = false
local desafio_mod_concluido = false
local falhas_segredo = 0
local pacote_underground_comprado = false

bigos.log("[MOD] eventos.lua ativo — monitorando BigMail, Terminal, BigDefender 97 e BigMonitor 97...")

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

-- ============================================================================
-- Arco Narrativo BigDefender 97: Infeccao Dinamica + Glitch + Desinfeccao
-- ============================================================================

local function disparar_anomalia_canal_09(origem)
    if anomalia_av_disparada then
        return
    end
    anomalia_av_disparada = true

    -- 1. Registra uma assinatura de ameaca dinamica na base do BigDefender 97
    bigos.register_threat({
        threat_id = "WORM.CANAL09.GLITCH",
        threat_name = "Canal09.VideoGlitch.Worm",
        severity = "Critica",
        signature_pattern = "BIGOS_SIG::WORM_CANAL09_GLITCH_97",
        description = "Worm de interferencia CRT originado no Canal 09. Esconde uma chave de auditoria no payload.",
        can_cure = true
    })

    -- 2. Injeta a assinatura em um arquivo suspeito no VFS
    bigos.infect_file(
        "/home/usuario/downloads/pacote_canal09.tmp",
        "WORM.CANAL09.GLITCH",
        "# Origem: " .. tostring(origem) .. "\n# Chave ofuscada aguardando desinfeccao no BigDefender 97."
    )

    -- 3. Ativa efeito visual sutil de glitch narrativo na UI ate o jogador curar a ameaca
    bigos.set_system_glitched(true, 0.45)

    bigos.big_say(
        "Ei!! A tela comecou a piscar depois que voce mexeu nesse arquivo! Abre o BigDefender 97 e limpa '/home/usuario/downloads/pacote_canal09.tmp' AGORA!",
        "Irritado"
    )
end

-- Dispara a anomalia se o jogador extrair um anexo suspeito ou baixar um arquivo da BBBS
bigos.on_event("AttachmentExtracted", function(data)
    if data.filename == "turbo_ram_97.sh" or data.filename == "decodificador_sys.txt" then
        disparar_anomalia_canal_09("anexo " .. tostring(data.filename))
    end
end)

bigos.on_event("FileDownloaded", function(data)
    if data.filename == "dossie_secreto.txt" or data.filename == "patch_seguranca.bin" then
        disparar_anomalia_canal_09("download " .. tostring(data.filename))
    end
end)

-- Quando o jogador cura uma ameaca critica no BigDefender 97, desativa o glitch e revela um codigo secreto
bigos.on_event("ThreatResolved", function(data)
    if data.action == "cured" and not anomalia_av_curada
        and (data.threat_id == "WORM.CANAL09.GLITCH" or data.threat_id == "TROJAN.BIGODE.97")
    then
        anomalia_av_curada = true
        bigos.set_system_glitched(false, 0.0)

        bigos.vfs_write(
            "/home/usuario/codigo_recuperado.txt",
            "=== CODIGO RECUPERADO PELO BIGDEFENDER 97 ===\n\n" ..
            "Ameaca desinfectada: " .. tostring(data.threat_id) .. "\n" ..
            "Arquivo analisado:   " .. tostring(data.vfs_path) .. "\n\n" ..
            "CODIGO DE ACESSO CANAL 09: BGD-97-OMEGA-404\n" ..
            "Guarde este codigo para o proximo contato do Operador Zero.\n"
        )

        bigos.alert(
            "BIGDEFENDER 97 // CODIGO REVELADO",
            "A desinfeccao removeu a interferencia CRT e extraiu um codigo oculto!\n\nCodigo: BGD-97-OMEGA-404\nSalvo em /home/usuario/codigo_recuperado.txt"
        )

        bigos.schedule_email(3.0, {
            id = "op_zero_av_cured",
            sender_name = "Operador Zero",
            sender_address = "op.zero@bigodecorp.intranet",
            subject = "Bom trabalho com o BigDefender 97 — Codigo BGD-97-OMEGA-404",
            timestamp = "14/10/1997 10:22",
            starred = true,
            body = "Vi nos logs do sistema que voce desinfectou a ameaca sem destruir o payload.\n\n" ..
                "O codigo BGD-97-OMEGA-404 que voce recuperou confirma que o malware foi plantado\n" ..
                "por dentro da propria Bigode Corp. Continue investigando a bww e a BBBS.\n\n" ..
                "-- Op. Zero"
        })
    end
end)

-- ============================================================================
-- Arco Narrativo BigMonitor 97: Processo Armadilha (92%+ CPU) e Pista no VFS
-- ============================================================================

local function disparar_processo_armadilha(origem)
    if sobrecarga_bww_disparada then
        return
    end
    sobrecarga_bww_disparada = true

    bigos.log("[MOD] Processo armadilha acionado via " .. tostring(origem))
    -- Injeta um processo misterioso que eleva a CPU total acima de 92% e da pista no nome
    bigos.spawn_process({
        name = "leak_sys_segredo.exe",
        cpu = 86.0,
        ram_kb = 22528,
        can_kill = true
    })
end

-- Visitar pagina suspeita na bww ou ler arquivo armadilha dispara sobrecarga de CPU
bigos.on_event("WebPageVisited", function(data)
    if data.url == "bww://secreto.bww" or data.url == "bww://canal09.bww" then
        disparar_processo_armadilha("bww (" .. tostring(data.url) .. ")")
    end
end)

bigos.on_event("FileRead", function(data)
    if data.path == "/home/usuario/mensagem_misteriosa.txt" and data.success then
        disparar_processo_armadilha("leitura de " .. tostring(data.path))
    end
end)

-- Ao finalizar o processo suspeito no BigMonitor 97, grava pista no VFS e exibe alerta
bigos.on_event("ProcessKilled", function(data)
    if data.was_narrative and data.process_name == "leak_sys_segredo.exe" and not sobrecarga_bww_resolvida then
        sobrecarga_bww_resolvida = true
        bigos.vfs_write(
            "/home/usuario/pista_processo.txt",
            "=== RASTREAMENTO DO BIGMONITOR 97 ===\n\n" ..
            "Processo encerrado: leak_sys_segredo.exe (PID " .. tostring(data.pid) .. ")\n" ..
            "Diretorio de origem interceptado: /sys/.segredo\n\n" ..
            "Dica: Verifique /sys com 'ls -a /sys' no Terminal e rode o BigDefender 97.\n"
        )
        bigos.alert(
            "BIGMONITOR 97 // DUMP DE MEMORIA",
            "O encerramento de 'leak_sys_segredo.exe' revelou uma pista!\nSalvo em /home/usuario/pista_processo.txt."
        )
    end
end)

-- ============================================================================
-- Arco Narrativo BigAmp 97: Sinal Oculto em Chiptune (.bmusic)
-- ============================================================================

bigos.on_event("MusicCueTriggered", function(data)
    if data.cue_id == "frequencia_oculta" and not sinal_audio_decodificado then
        sinal_audio_decodificado = true

        bigos.vfs_write(
            "/home/usuario/sinal_audio_decodificado.txt",
            "=== SINAL DE AUDIO DECODIFICADO (BIGAMP 97) ===\n\n" ..
            "Faixa: " .. tostring(data.title) .. "\n" ..
            "Passo: " .. tostring(data.step) .. "\n" ..
            "Payload interceptado: " .. tostring(data.payload) .. "\n"
        )

        bigos.alert(
            "BIGAMP 97 // SINAL OCULTO DETECTADO",
            "Uma transmissao oculta foi extraida da faixa '" .. tostring(data.title) .. "'!\nSalvo em /home/usuario/sinal_audio_decodificado.txt."
        )
    end
end)

-- ============================================================================
-- Arco Narrativo BigDev Studio: Desafio Dinamico ao ler e-mail ou acessar /sys
-- ============================================================================

local function acionar_desafio_decodificador_canal09()
    if desafio_mod_lancado then
        return
    end
    desafio_mod_lancado = true

    -- Desbloqueia BigBASIC e registra um desafio dinamico exclusivo desta missao
    bigos.unlock_dev_tool("BigBasic")
    bigos.register_dev_challenge({
        id = "mod_decodificador_canal09",
        title = "Missao Canal 09: Decodificador +10 (BigBASIC)",
        briefing = "Voce interceptou um pacote encriptado do Canal 09!\nSome 10 a cada numero recebido em IN e envie para OUT.",
        tool = "BigBasic",
        input = { 5, 12, -3, 20 },
        expected_output = { 15, 22, 7, 30 },
        starter_code = "10 LER X\n20 ' Some 10 em X aqui\n30 ENVIAR X\n40 IRPARA 10\n",
        manual_hint = "Substitua a linha 20 por: 20 LET X = X + 10"
    })
    bigos.open_dev_challenge("mod_decodificador_canal09")
end

bigos.on_event("EmailRead", function(data)
    if data.id == "op_zero_02" then
        acionar_desafio_decodificador_canal09()
    end
end)

bigos.on_event("DevChallengeSolved", function(data)
    if data.challenge_id == "mod_decodificador_canal09" and not desafio_mod_concluido then
        desafio_mod_concluido = true
        bigos.vfs_write(
            "/home/usuario/downloads/chave_mestra_canal09.txt",
            "=== CHAVE MESTRA DO CANAL 09 ===\n\n" ..
            "Desafio resolvido em " .. tostring(data.lines_used) .. " linhas!\n" ..
            "CHAVE_MESTRA=BIGOS-97-DEV-MASTER\n"
        )
        bigos.big_say(
            "Uau! Voce resolveu o decodificador do Canal 09 no BigDev Studio e liberou 'chave_mestra_canal09.txt' nos downloads!",
            "Surpreso"
        )
    end
end)

-- ============================================================================
-- Pegadinha Narrativa MagicWord: 3 falhas em /sys/.segredo ativam o bloqueio!
-- ============================================================================

bigos.on_event("FileAccessDenied", function(data)
    if data.path == "/sys/.segredo" then
        falhas_segredo = falhas_segredo + 1
        if falhas_segredo >= 3 then
            falhas_segredo = 0
            bigos.trigger_magic_word({
                immediate = true,
                reason = "invasao_sys_segredo"
            })
        end
    end
end)

-- ============================================================================
-- Arco Financeiro BigMoney 97: Informante Underground (Conta 9912-0001-SYS)
-- ============================================================================
-- Se o jogador enviar uma transferencia (TED) de pelo menos B$ 50,00 para a
-- conta underground "9912-0001-SYS", o informante libera um arquivo secreto no
-- VFS e desbloqueia a ferramenta BigASM no BigDev Studio.

bigos.on_event("FundsSent", function(data)
    if data.target_account == "9912-0001-SYS" and data.amount >= 50.0 and not pacote_underground_comprado then
        pacote_underground_comprado = true

        bigos.vfs_write(
            "/home/usuario/downloads/dossie_underground.txt",
            "=== PACOTE UNDERGROUND // CONTA 9912-0001-SYS ===\n\n" ..
            "Pagamento confirmado: B$ " .. string.format("%.2f", data.amount) .. "\n" ..
            "Saldo restante reportado: B$ " .. string.format("%.2f", bigos.get_balance()) .. "\n\n" ..
            "Conforme combinado, liberamos o modulo BigASM no seu BigDev Studio.\n" ..
            "Nao mencione esta transferencia no BigMail.\n"
        )

        bigos.unlock_dev_tool("BigAsm")

        bigos.big_say(
            "Espera ai... voce acabou de comprar um pacote pirata via TED no BigMoney 97?! E liberou o BigASM?!",
            "Surpreso"
        )

        bigos.alert(
            "BIGMONEY 97 // ENTREGA UNDERGROUND",
            "Transferencia para 9912-0001-SYS confirmada!\n" ..
            "Arquivo secreto salvo em /home/usuario/downloads/dossie_underground.txt\n" ..
            "e ferramenta BigASM desbloqueada no BigDev Studio."
        )
    end
end)
