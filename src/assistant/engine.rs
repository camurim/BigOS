use chrono::Local;

use crate::kernel::events::SystemCommand;
use crate::kernel::process::AppKind;
use crate::kernel::BigKernel;

/// Motor de interpretação local do assistente virtual "Big" (100% Rust puro, offline).
/// Retorna `(resposta_textual, comando_opcional_do_kernel)`.
pub fn respond(input: &str, kernel: &BigKernel) -> (String, Option<SystemCommand>) {
    let normalized = input.trim().to_lowercase();

    if normalized.is_empty() {
        return (
            "Ola! Sou o Big. Digite 'ajuda' para ver como posso controlar o BigOS.".to_string(),
            None,
        );
    }

    if normalized.contains("terminal") || normalized.contains("shell") || normalized.contains("cmd")
    {
        return (
            "Abrindo o Terminal (bigsh) para voce.".to_string(),
            Some(SystemCommand::OpenApp(AppKind::Terminal)),
        );
    }

    if normalized.contains("arquivo") || normalized.contains("pasta") || normalized.contains("vfs")
    {
        return (
            "Abrindo o Gerenciador de Arquivos no VFS.".to_string(),
            Some(SystemCommand::OpenApp(AppKind::file_manager_home())),
        );
    }

    if normalized.contains("nota") || normalized.contains("texto") || normalized.contains("editor")
    {
        return (
            "Abrindo Notas.txt no editor do BigOS.".to_string(),
            Some(SystemCommand::OpenFile(
                "/home/usuario/Notas.txt".to_string(),
            )),
        );
    }

    if normalized.contains("segredo") || normalized.contains("sys") {
        return (
            "Hmm... /sys e area restrita da engenharia. Eu definitivamente nao deveria mencionar 'ls -a /sys' nem 'build_codename' em /sys/bigos.conf.".to_string(),
            None,
        );
    }

    if normalized.contains("organiza") || normalized.contains("cascata") {
        return (
            "Reorganizando todas as janelas em cascata.".to_string(),
            Some(SystemCommand::ArrangeWindows),
        );
    }

    if normalized.contains("hora") || normalized.contains("relogio") || normalized.contains("data")
    {
        let now = Local::now().format("%d/%m/%Y %H:%M:%S");
        return (format!("Horario local do sistema: {now}."), None);
    }

    if normalized.contains("status")
        || normalized.contains("processo")
        || normalized.contains("sistema")
    {
        let count = kernel.processes.windows().len();
        let ev_count = kernel.events.history().len();
        return (
            format!(
                "BigKernel 0.1.0 operando normalmente.\nJanelas/processos ativos: {count}.\nEventos registrados no EventBus: {ev_count}."
            ),
            None,
        );
    }

    if normalized.contains("ajuda") || normalized.contains("help") || normalized.contains("comandos")
    {
        return (
            "Posso ajudar com:\n\
             - 'abrir terminal'\n\
             - 'abrir arquivos'\n\
             - 'abrir notas'\n\
             - 'organizar janelas'\n\
             - 'status do sistema'\n\
             - 'que horas sao'"
                .to_string(),
            None,
        );
    }

    (
        format!(
            "Recebi: \"{input}\". Ainda estou no modo offline local — digite 'ajuda' para ver comandos que posso executar no BigOS."
        ),
        None,
    )
}
