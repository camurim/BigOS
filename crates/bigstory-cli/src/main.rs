use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bigstory_core::{
    validate_lua_syntax_with_manifest, BigOsManifest, CritiqueSeverity, GeminiClient, GeminiConfig,
    NarrativeCritique,
};
use clap::{Parser, Subcommand};

/// BigStory — Ferramenta externa de auditoria narrativa e geração de mods Lua para o BigOS.
#[derive(Debug, Parser)]
#[command(
    name = "bigstory",
    version,
    about = "Audita roteiros contra o contrato real do BigOS, gera mods Lua e valida scripts offline.",
    long_about = None
)]
struct Cli {
    /// Arquivo de configuracao JSON alternativo contendo `api_key` e `model` (opcional).
    #[arg(long, global = true, value_name = "CONFIG_JSON")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Audita um roteiro em linguagem natural, gera um mod .lua e valida sua sintaxe localmente.
    Generate {
        /// Caminho do arquivo de roteiro (.txt/.md) ou '-' para ler da entrada padrao (stdin).
        #[arg(value_name = "ARQUIVO_ROTEIRO")]
        input: String,

        /// Caminho do arquivo .lua de saida a ser gravado.
        #[arg(short = 'o', long = "output", value_name = "SAIDA_LUA")]
        output: PathBuf,

        /// Manifesto JSON externo (bigos_manifest.json) para sobrescrever o contrato embutido.
        #[arg(long = "context", value_name = "MANIFESTO_JSON")]
        context: Option<PathBuf>,

        /// Aborta sem gravar o arquivo de saida caso haja qualquer critica de severidade 'Erro'.
        #[arg(long)]
        strict: bool,

        /// Sobrescreve o modelo Gemini utilizado (ex: gemini-2.5-flash).
        #[arg(long, value_name = "MODELO")]
        model: Option<String>,
    },

    /// Executa apenas a auditoria/critica de consistencia do roteiro sem gerar arquivo .lua.
    Check {
        /// Caminho do arquivo de roteiro (.txt/.md) ou '-' para ler da entrada padrao (stdin).
        #[arg(value_name = "ARQUIVO_ROTEIRO")]
        input: String,

        /// Manifesto JSON externo (bigos_manifest.json) para sobrescrever o contrato embutido.
        #[arg(long = "context", value_name = "MANIFESTO_JSON")]
        context: Option<PathBuf>,

        /// Retorna codigo de saida 1 se houver qualquer critica de severidade 'Erro'.
        #[arg(long)]
        strict: bool,

        /// Sobrescreve o modelo Gemini utilizado (ex: gemini-2.5-flash).
        #[arg(long, value_name = "MODELO")]
        model: Option<String>,
    },

    /// Valida localmente (offline, sem API) a sintaxe Lua 5.4 e chamadas a tabela bigos.*.
    Validate {
        /// Caminho do script .lua a validar (ou '-' para ler da entrada padrao).
        #[arg(value_name = "SCRIPT_LUA")]
        script: String,

        /// Manifesto JSON externo (bigos_manifest.json) para validar funcoes bigos.*.
        #[arg(long = "context", value_name = "MANIFESTO_JSON")]
        context: Option<PathBuf>,
    },

    /// Exporta o manifesto oficial atual do BigOS (apps, eventos, VFS e API bigos.*) em JSON.
    ExportManifest {
        /// Caminho do arquivo JSON de destino.
        #[arg(
            short = 'o',
            long = "output",
            default_value = "bigos_manifest.json",
            value_name = "SAIDA_JSON"
        )]
        output: PathBuf,
    },
}

struct Ansi {
    enabled: bool,
}

impl Ansi {
    fn detect() -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        Self { enabled: !no_color }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.enabled {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn bold_red(&self, text: &str) -> String {
        self.paint("1;31", text)
    }

    fn bold_yellow(&self, text: &str) -> String {
        self.paint("1;33", text)
    }

    fn bold_green(&self, text: &str) -> String {
        self.paint("1;32", text)
    }

    fn bold_cyan(&self, text: &str) -> String {
        self.paint("1;36", text)
    }

    fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
}

fn read_input_source(spec: &str) -> Result<String, String> {
    if spec == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Falha ao ler da entrada padrao (stdin): {e}"))?;
        Ok(buf)
    } else {
        fs::read_to_string(spec).map_err(|e| format!("Falha ao ler arquivo '{spec}': {e}"))
    }
}

fn resolve_gemini_client(
    config_path: Option<&Path>,
    model_override: Option<String>,
) -> Result<GeminiClient, String> {
    let mut cfg = GeminiConfig::resolve(config_path)?;
    if let Some(m) = model_override {
        if !m.trim().is_empty() {
            cfg = cfg.with_model(m);
        }
    }
    Ok(GeminiClient::new(cfg))
}

fn print_critiques(critiques: &[NarrativeCritique], ansi: &Ansi) {
    if critiques.is_empty() {
        println!(
            "{}",
            ansi.bold_green("[OK] Nenhuma inconsistencia narrativa encontrada! Roteiro 100% compativel com o BigOS.")
        );
        return;
    }

    let errors = critiques
        .iter()
        .filter(|c| c.severity == CritiqueSeverity::Erro)
        .count();
    let warnings = critiques.len() - errors;

    println!(
        "{}",
        ansi.bold_cyan(&format!(
            "=== Auditoria Narrativa BigStory ({errors} erro(s), {warnings} aviso(s)) ==="
        ))
    );

    for (idx, c) in critiques.iter().enumerate() {
        let badge = match c.severity {
            CritiqueSeverity::Erro => ansi.bold_red("[ERRO]"),
            CritiqueSeverity::Aviso => ansi.bold_yellow("[AVISO]"),
        };
        println!("\n{}. {} {}", idx + 1, badge, ansi.dim(&format!("\"{}\"", c.excerpt)));
        println!("   Motivo:   {}", c.reason);
        println!("   Sugestao: {}", ansi.bold_cyan(&c.suggestion));
    }
    println!();
}

fn write_output_file(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "Falha ao criar diretorio '{}': {e}",
                    parent.display()
                )
            })?;
        }
    }
    fs::write(path, contents)
        .map_err(|e| format!("Falha ao gravar arquivo '{}': {e}", path.display()))
}

fn run(cli: Cli) -> ExitCode {
    let ansi = Ansi::detect();

    match cli.command {
        Commands::Generate {
            input,
            output,
            context,
            strict,
            model,
        } => {
            let manifest = match BigOsManifest::load_from_file_or_default(context.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            let story_text = match read_input_source(&input) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            let client = match resolve_gemini_client(cli.config.as_deref(), model) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };

            println!(
                "{}",
                ansi.dim("Consultando Gemini com o contrato oficial do BigOS...")
            );
            let result = match client.generate_story_mod(&story_text, &manifest) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };

            if !result.summary.trim().is_empty() {
                println!("Resumo: {}\n", result.summary);
            }
            print_critiques(&result.critiques, &ansi);

            if strict && result.has_errors() {
                eprintln!(
                    "{}",
                    ansi.bold_red(
                        "Modo --strict ativo: gravacao abortada devido a inconsistencias de severidade 'Erro'."
                    )
                );
                return ExitCode::FAILURE;
            }

            if let Err(e) = write_output_file(&output, &result.lua_code) {
                eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                return ExitCode::FAILURE;
            }
            println!(
                "{} Script gravado em: {}",
                ansi.bold_green("[SALVO]"),
                output.display()
            );

            match validate_lua_syntax_with_manifest(&result.lua_code, &manifest) {
                Ok(()) => {
                    println!(
                        "{}",
                        ansi.bold_green(
                            "[OK] Validacao local Lua 5.4 (mlua): sintaxe e chamadas bigos.* validas!"
                        )
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!(
                        "{} Falha na validacao Lua 5.4 do arquivo gerado:\n{err}",
                        ansi.bold_red("[ERRO LUA]")
                    );
                    ExitCode::FAILURE
                }
            }
        }

        Commands::Check {
            input,
            context,
            strict,
            model,
        } => {
            let manifest = match BigOsManifest::load_from_file_or_default(context.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            let story_text = match read_input_source(&input) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            let client = match resolve_gemini_client(cli.config.as_deref(), model) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };

            println!(
                "{}",
                ansi.dim("Auditando consistencia do roteiro contra o manifesto do BigOS...")
            );
            let result = match client.generate_story_mod(&story_text, &manifest) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };

            if !result.summary.trim().is_empty() {
                println!("Resumo: {}\n", result.summary);
            }
            print_critiques(&result.critiques, &ansi);

            if strict && result.has_errors() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }

        Commands::Validate { script, context } => {
            let manifest = match BigOsManifest::load_from_file_or_default(context.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            let code = match read_input_source(&script) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };

            match validate_lua_syntax_with_manifest(&code, &manifest) {
                Ok(()) => {
                    println!(
                        "{}",
                        ansi.bold_green(&format!(
                            "[OK] '{script}' validado com sucesso (sintaxe Lua 5.4 e contrato bigos.* ok)!"
                        ))
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{} {err}", ansi.bold_red("[ERRO DE VALIDACAO]"));
                    ExitCode::FAILURE
                }
            }
        }

        Commands::ExportManifest { output } => {
            let manifest = BigOsManifest::embedded_default();
            let json = match manifest.to_json_pretty() {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("{} Falha ao serializar manifesto: {e}", ansi.bold_red("[ERRO]"));
                    return ExitCode::FAILURE;
                }
            };
            if let Err(e) = write_output_file(&output, &json) {
                eprintln!("{} {e}", ansi.bold_red("[ERRO]"));
                return ExitCode::FAILURE;
            }
            println!(
                "{} Manifesto oficial do BigOS exportado para '{}' ({} apps, {} eventos, {} funcoes bigos.*).",
                ansi.bold_green("[OK]"),
                output.display(),
                manifest.apps.len(),
                manifest.events.len(),
                manifest.lua_api.len()
            );
            ExitCode::SUCCESS
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    run(cli)
}
