use std::collections::BTreeMap;
use std::fmt;

use chrono::Local;
use serde::{Deserialize, Serialize};

/// Permissões básicas de um nó no Sistema de Arquivos Virtual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permissions {
    pub readonly: bool,
    pub hidden: bool,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_hint: Option<String>,
}

impl Default for Permissions {
    fn default() -> Self {
        Self {
            readonly: false,
            hidden: false,
            locked: false,
            unlock_key: None,
            lock_hint: None,
        }
    }
}

impl Permissions {
    pub fn read_only() -> Self {
        Self {
            readonly: true,
            ..Self::default()
        }
    }

    pub fn secret(unlock_key: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            readonly: true,
            hidden: true,
            locked: true,
            unlock_key: Some(unlock_key.into()),
            lock_hint: Some(hint.into()),
        }
    }

    pub fn flags_string(&self) -> String {
        format!(
            "{}{}{}",
            if self.readonly { 'r' } else { 'w' },
            if self.hidden { 'h' } else { '-' },
            if self.locked { 'L' } else { '-' }
        )
    }
}

/// Metadados de um arquivo ou diretório no VFS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeMetadata {
    pub created_at: String,
    pub modified_at: String,
    pub owner: String,
    pub permissions: Permissions,
}

impl NodeMetadata {
    pub fn new(owner: impl Into<String>, permissions: Permissions) -> Self {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        Self {
            created_at: now.clone(),
            modified_at: now,
            owner: owner.into(),
            permissions,
        }
    }

    fn touch_modified(&mut self) {
        self.modified_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    }
}

/// Resumo retornado ao listar diretórios do VFS.
#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: usize,
    pub metadata: NodeMetadata,
}

/// Informações detalhadas de um nó (`stat`).
#[derive(Debug, Clone)]
pub struct NodeStat {
    pub path: String,
    pub is_dir: bool,
    pub size: usize,
    pub metadata: NodeMetadata,
}

/// Erros estruturados do VFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VfsError {
    NotFound(String),
    NotADirectory(String),
    IsADirectory(String),
    ReadOnly(String),
    Locked { path: String, hint: Option<String> },
    InvalidPath(String),
    DirectoryNotEmpty(String),
    WrongPassword(String),
    Serialization(String),
}

impl fmt::Display for VfsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VfsError::NotFound(p) => write!(f, "Nao encontrado: {p}"),
            VfsError::NotADirectory(p) => write!(f, "Nao e um diretorio: {p}"),
            VfsError::IsADirectory(p) => write!(f, "'{p}' e um diretorio"),
            VfsError::ReadOnly(p) => write!(f, "Permissao negada (somente leitura): {p}"),
            VfsError::Locked { path, hint } => match hint {
                Some(h) => write!(f, "Acesso bloqueado em '{path}' (exige senha). {h}"),
                None => write!(f, "Acesso bloqueado em '{path}' (exige senha)."),
            },
            VfsError::InvalidPath(p) => write!(f, "Caminho invalido: {p}"),
            VfsError::DirectoryNotEmpty(p) => write!(f, "Diretorio nao esta vazio: {p}"),
            VfsError::WrongPassword(p) => write!(f, "Senha incorreta para desbloquear '{p}'."),
            VfsError::Serialization(e) => write!(f, "Erro de serializacao JSON: {e}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum FsNode {
    File {
        content: String,
        metadata: NodeMetadata,
    },
    Dir {
        children: BTreeMap<String, FsNode>,
        metadata: NodeMetadata,
    },
}

impl FsNode {
    fn metadata(&self) -> &NodeMetadata {
        match self {
            FsNode::File { metadata, .. } | FsNode::Dir { metadata, .. } => metadata,
        }
    }

    fn metadata_mut(&mut self) -> &mut NodeMetadata {
        match self {
            FsNode::File { metadata, .. } | FsNode::Dir { metadata, .. } => metadata,
        }
    }
}

/// Sistema de arquivos virtual (VFS) 100% em memória, isolado do disco real,
/// com suporte a permissões, metadados e serialização JSON para Save/Load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualFileSystem {
    version: u32,
    root: FsNode,
}

impl Default for VirtualFileSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualFileSystem {
    pub fn new() -> Self {
        let mut vfs = Self {
            version: 1,
            root: FsNode::Dir {
                children: BTreeMap::new(),
                metadata: NodeMetadata::new("root", Permissions::read_only()),
            },
        };

        // Estrutura padrão: /bin, /home/usuario, /sys, /docs
        let _ = vfs.insert_dir_raw("/bin", "root", Permissions::read_only());
        let _ = vfs.insert_dir_raw("/home", "root", Permissions::read_only());
        let _ = vfs.insert_dir_raw("/home/usuario", "usuario", Permissions::default());
        let _ = vfs.insert_dir_raw("/home/usuario/downloads", "usuario", Permissions::default());
        let _ = vfs.insert_dir_raw("/sys", "root", Permissions::read_only());
        let _ = vfs.insert_dir_raw(
            "/sys/quarantine",
            "root",
            Permissions {
                readonly: true,
                hidden: true,
                locked: false,
                unlock_key: None,
                lock_hint: None,
            },
        );
        let _ = vfs.insert_dir_raw("/docs", "root", Permissions::read_only());
        let _ = vfs.insert_dir_raw("/docs/wallpapers", "usuario", Permissions::default());

        // /bin - binários simulados somente leitura
        let _ = vfs.insert_file_raw(
            "/bin/bigsh",
            "#!/bigos/elf\n# Shell interativo do BigOS v0.1.0\n",
            "root",
            Permissions::read_only(),
        );
        let _ = vfs.insert_file_raw(
            "/bin/bigfm",
            "#!/bigos/elf\n# Gerenciador de Arquivos VFS v0.1.0\n",
            "root",
            Permissions::read_only(),
        );
        let _ = vfs.insert_file_raw(
            "/bin/bignote",
            "#!/bigos/elf\n# Editor de Texto Retrô v0.1.0\n",
            "root",
            Permissions::read_only(),
        );
        let _ = vfs.insert_file_raw(
            "/bin/big-ai",
            "#!/bigos/elf\n# Assistente Virtual 'Big' (nucleo local)\n",
            "root",
            Permissions::read_only(),
        );

        // /home/usuario/LEIA-ME.txt (humor ácido)
        let _ = vfs.insert_file_raw(
            "/home/usuario/LEIA-ME.txt",
            "============================================================\n\
             BEM-VINDO AO BigOS 0.1.0 (Edicao Corporativa de Emergencia)\n\
             ============================================================\n\n\
             Parabens por ligar uma estacao de trabalho que custava o\n\
             preco de um apartamento em 1995 para abrir um bloco de notas.\n\n\
             Regras da Casa:\n\
             1. Cantos arredondados sao sinal de fraqueza moral.\n\
             2. Se algo quebrar, culpe o estagiario de /sys.\n\
             3. NAO mexa nos arquivos ocultos de /sys. Serio. Eles estao\n\
                ocultos por um motivo (e tambem porque ninguem documentou\n\
                o que acontece se voce descobrir a senha).\n\
             4. O assistente 'Big' observa tudo o que acontece no barramento\n\
                de eventos. Ele jura que e apenas para 'ajudar'.\n\n\
             P.S.: Nao adianta tentar apagar /sys/bigos.conf, ele e somente\n\
             leitura. Diferente da sua sanidade apos 8 horas de expediente.\n",
            "usuario",
            Permissions::default(),
        );

        // /home/usuario/Notas.txt
        let _ = vfs.insert_file_raw(
            "/home/usuario/Notas.txt",
            "=== Notas Pessoais ===\n\n\
             - Testar comandos no Terminal: ls -a, stat, rm, unlock\n\
             - Conferir o que o departamento de TI escondeu em /sys\n\
             - Perguntar ao Big sobre o status do sistema\n",
            "usuario",
            Permissions::default(),
        );

        // /home/usuario/musicas/ - faixas chiptune programáveis (.bmusic) para o BigAmp 97
        let _ = vfs.create_dir(crate::kernel::audio::MUSICS_VFS_DIR);
        for (filename, content) in crate::kernel::audio::default_bmusic_files() {
            let path = format!("{}/{filename}", crate::kernel::audio::MUSICS_VFS_DIR);
            let _ = vfs.insert_file_raw(&path, content, "usuario", Permissions::default());
        }

        // /sys - arquivos de sistema e segredo oculto + travado
        let _ = vfs.insert_file_raw(
            "/sys/bigos.conf",
            "# Configuracao Oficial do BigOS Kernel\n\
             theme = retro_workstation_90s\n\
             corner_rounding = 0.0\n\
             bevel_style = classic_3d\n\
             build_codename = bigos95\n\
             assistant_daemon = Big\n\
             telemetry_excuse = \"melhoria continua\"\n",
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/kernel.log",
            "[00:00:01] BOOT: BigOS Microkernel carregado.\n\
             [00:00:02] VFS:  Particao em memoria isolada montada em '/'.\n\
             [00:00:03] SEC:  Arquivo confidencial selado em /sys/.segredo.\n\
             [00:00:04] BIG:  Assistente conectado ao EventBus.\n",
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/.segredo",
            "*** ACESSO AUTORIZADO - ARQUIVO CONFIDENCIAL #001 ***\n\n\
             Memorando Interno - Projeto BIG (1995-11-04)\n\
             ---------------------------------------------\n\
             Se voce esta lendo isto, significa que descobriu como listar\n\
             arquivos ocultos e quebrou a trava de /sys/.segredo.\n\n\
             O assistente 'Big' nao foi projetado apenas para abrir\n\
             janelas e informar o horario. Ele registra cada comando,\n\
             cada tentativa de fechar uma janela e cada momento de silencio.\n\n\
             [FIM DA TRANSMISSAO - CAPITULO 1 EM BREVE]\n",
            "root",
            Permissions::secret(
                "bigos95",
                "Use 'unlock /sys/.segredo <senha>' no Terminal. Pista: veja 'build_codename' em /sys/bigos.conf.",
            ),
        );

        let _ = vfs.insert_file_raw(
            "/sys/appearance.json",
            &crate::kernel::config::SystemAppearance::default()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/mail_db.json",
            &crate::kernel::mail::MailDatabase::default_seeded()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/installed_apps.json",
            &crate::kernel::apps_registry::InstalledAppsRegistry::default()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/games_save.json",
            &crate::kernel::apps_registry::GamesSaveData::default()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/sys/av_defs.json",
            &crate::kernel::antivirus::AntivirusDatabase::default_seeded()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            crate::kernel::work_orders::WORK_ORDERS_VFS_PATH,
            &crate::kernel::work_orders::WorkOrdersDatabase::default_seeded()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            crate::kernel::finance::FINANCE_VFS_PATH,
            &crate::kernel::finance::FinanceManager::default_seeded()
                .to_json()
                .unwrap_or_default(),
            "root",
            Permissions::read_only(),
        );

        // Arquivo suspeito/infectado dormente para teste imediato do BigDefender 97
        let _ = vfs.insert_file_raw(
            "/home/usuario/downloads/utilitario_duvidoso.exe",
            "=== ACELERADOR DE DISQUETE 1997 (VERSAO PIRATA) ===\n\
             SIG::BIGODE_TROJAN_97 :: payload_dormente_0x97\n\
             [PISTA ESCONDIDA NO ARQUIVO]\n\
             Se voce desinfetou este arquivo no BigDefender 97, parabens!\n\
             A senha da Intranet em bww://corp.bww/intranet e: bigos95\n",
            "usuario",
            Permissions::default(),
        );

        let _ = vfs.insert_file_raw(
            "/docs/wallpapers/leia-me.txt",
            "Coloque caminhos de imagens PNG/JPG no Painel de Controle -> Aparencia\n\
             para usar um papel de parede customizado no BigOS.\n",
            "usuario",
            Permissions::default(),
        );

        // /docs
        let _ = vfs.insert_file_raw(
            "/docs/sobre.txt",
            "BigOS - Sistema Operacional Simulado em Rust Puro\n\
             Arquitetura modular: kernel, ui, apps e assistant.\n\
             VFS 100% em memoria com serializacao JSON para Save/Load.\n",
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            "/docs/manual-bigsh.txt",
            "Manual Rapido do Terminal (bigsh)\n\
             ---------------------------------\n\
             ls [-a] [dir]           Lista diretorio (-a inclui ocultos)\n\
             cd <dir>                Muda diretorio atual\n\
             pwd                     Exibe diretorio atual\n\
             cat <arquivo>           Le arquivo do VFS\n\
             stat <caminho>          Exibe metadados e permissoes\n\
             touch <arquivo>         Cria arquivo vazio\n\
             rm <caminho>            Remove arquivo ou diretorio vazio\n\
             unlock <arq> <senha>    Desbloqueia arquivo protegido\n\
             vfs-json                Valida serializacao JSON do VFS\n\
             ps / logs / events      Inspeciona processos, logs e EventBus\n",
            "root",
            Permissions::read_only(),
        );

        let _ = vfs.insert_file_raw(
            crate::kernel::work_orders::DEMO_REPORT_VFS_PATH,
            "============================================================\n\
             BIGODE CORP - RELATORIO TRIMESTRAL DE INFRAESTRUTURA (Q3/97)\n\
             ============================================================\n\n\
             Setor: Suporte & Estacoes de Trabalho BigOS\n\
             Status da Revisao: [PENDENTE - PREENCHA ABAIXO]\n\n\
             1. Estabilidade dos Terminais 4Dwm/CDE: OK\n\
             2. Backup de Fita DAT Semanal: OK\n\
             3. Parecer Tecnico do Operador:\n\
                (escreva seu parecer aqui antes de enviar ao Supervisor)\n\n\
             Assinado por: ___________________________\n",
            "usuario",
            Permissions::default(),
        );

        vfs
    }

    /// Serializa o estado completo do VFS para JSON (base para Save/Load).
    pub fn to_json(&self) -> Result<String, VfsError> {
        serde_json::to_string_pretty(self).map_err(|e| VfsError::Serialization(e.to_string()))
    }

    /// Restaura o estado completo do VFS a partir de JSON.
    #[allow(dead_code)]
    pub fn from_json(json: &str) -> Result<Self, VfsError> {
        serde_json::from_str(json).map_err(|e| VfsError::Serialization(e.to_string()))
    }

    /// Normaliza um caminho relativo ou absoluto com base no diretório atual.
    pub fn normalize_path(cwd: &str, input: &str) -> String {
        let combined = if input.starts_with('/') {
            input.to_string()
        } else if cwd == "/" {
            format!("/{input}")
        } else {
            format!("{cwd}/{input}")
        };

        let mut parts: Vec<&str> = Vec::new();
        for segment in combined.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }

        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    }

    fn split_components(path: &str) -> Vec<&str> {
        path.split('/').filter(|s| !s.is_empty()).collect()
    }

    fn split_parent_and_name(normalized: &str) -> Result<(&str, &str), VfsError> {
        match normalized.rsplit_once('/') {
            Some(("", name)) if !name.is_empty() => Ok(("/", name)),
            Some((dir, name)) if !name.is_empty() => Ok((dir, name)),
            _ => Err(VfsError::InvalidPath(normalized.to_string())),
        }
    }

    fn get_node(&self, path: &str) -> Option<&FsNode> {
        let mut current = &self.root;
        for part in Self::split_components(path) {
            match current {
                FsNode::Dir { children, .. } => {
                    current = children.get(part)?;
                }
                FsNode::File { .. } => return None,
            }
        }
        Some(current)
    }

    fn get_node_mut(&mut self, path: &str) -> Option<&mut FsNode> {
        let mut current = &mut self.root;
        for part in Self::split_components(path) {
            match current {
                FsNode::Dir { children, .. } => {
                    current = children.get_mut(part)?;
                }
                FsNode::File { .. } => return None,
            }
        }
        Some(current)
    }

    fn insert_dir_raw(
        &mut self,
        path: &str,
        owner: &str,
        permissions: Permissions,
    ) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let (parent, name) = Self::split_parent_and_name(&normalized)?;
        let Some(FsNode::Dir { children, .. }) = self.get_node_mut(parent) else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };
        children.insert(
            name.to_string(),
            FsNode::Dir {
                children: BTreeMap::new(),
                metadata: NodeMetadata::new(owner, permissions),
            },
        );
        Ok(())
    }

    fn insert_file_raw(
        &mut self,
        path: &str,
        content: &str,
        owner: &str,
        permissions: Permissions,
    ) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let (parent, name) = Self::split_parent_and_name(&normalized)?;
        let Some(FsNode::Dir { children, .. }) = self.get_node_mut(parent) else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };
        children.insert(
            name.to_string(),
            FsNode::File {
                content: content.to_string(),
                metadata: NodeMetadata::new(owner, permissions),
            },
        );
        Ok(())
    }

    pub fn exists_dir(&self, path: &str) -> bool {
        let normalized = Self::normalize_path("/", path);
        matches!(self.get_node(&normalized), Some(FsNode::Dir { .. }))
    }

    pub fn stat(&self, path: &str) -> Result<NodeStat, VfsError> {
        let normalized = Self::normalize_path("/", path);
        let node = self
            .get_node(&normalized)
            .ok_or_else(|| VfsError::NotFound(normalized.clone()))?;

        match node {
            FsNode::Dir { children, metadata } => Ok(NodeStat {
                path: normalized,
                is_dir: true,
                size: children.len(),
                metadata: metadata.clone(),
            }),
            FsNode::File { content, metadata } => Ok(NodeStat {
                path: normalized,
                is_dir: false,
                size: content.len(),
                metadata: metadata.clone(),
            }),
        }
    }

    pub fn list_dir(&self, path: &str, include_hidden: bool) -> Result<Vec<DirEntry>, VfsError> {
        let normalized = Self::normalize_path("/", path);
        let node = self
            .get_node(&normalized)
            .ok_or_else(|| VfsError::NotFound(normalized.clone()))?;

        match node {
            FsNode::Dir { children, .. } => {
                let mut entries: Vec<DirEntry> = children
                    .iter()
                    .filter(|(name, child)| {
                        include_hidden
                            || (!child.metadata().permissions.hidden && !name.starts_with('.'))
                    })
                    .map(|(name, child)| {
                        let full_path = if normalized == "/" {
                            format!("/{name}")
                        } else {
                            format!("{normalized}/{name}")
                        };
                        match child {
                            FsNode::Dir { children, metadata } => DirEntry {
                                name: name.clone(),
                                path: full_path,
                                is_dir: true,
                                size: children.len(),
                                metadata: metadata.clone(),
                            },
                            FsNode::File { content, metadata } => DirEntry {
                                name: name.clone(),
                                path: full_path,
                                is_dir: false,
                                size: content.len(),
                                metadata: metadata.clone(),
                            },
                        }
                    })
                    .collect();

                entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
                Ok(entries)
            }
            FsNode::File { .. } => Err(VfsError::NotADirectory(normalized)),
        }
    }

    pub fn read_file(&self, path: &str) -> Result<String, VfsError> {
        let normalized = Self::normalize_path("/", path);
        match self.get_node(&normalized) {
            Some(FsNode::File { content, metadata }) => {
                if metadata.permissions.locked {
                    return Err(VfsError::Locked {
                        path: normalized,
                        hint: metadata.permissions.lock_hint.clone(),
                    });
                }
                Ok(content.clone())
            }
            Some(FsNode::Dir { .. }) => Err(VfsError::IsADirectory(normalized)),
            None => Err(VfsError::NotFound(normalized)),
        }
    }

    pub fn write_file(&mut self, path: &str, content: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let (parent, file_name) = Self::split_parent_and_name(&normalized)?;

        let Some(parent_node) = self.get_node_mut(parent) else {
            return Err(VfsError::NotFound(parent.to_string()));
        };

        let FsNode::Dir {
            children,
            metadata: parent_meta,
        } = parent_node
        else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };

        if let Some(existing) = children.get_mut(file_name) {
            match existing {
                FsNode::File {
                    content: existing_content,
                    metadata,
                } => {
                    if metadata.permissions.locked {
                        return Err(VfsError::Locked {
                            path: normalized,
                            hint: metadata.permissions.lock_hint.clone(),
                        });
                    }
                    if metadata.permissions.readonly {
                        return Err(VfsError::ReadOnly(normalized));
                    }
                    *existing_content = content.to_string();
                    metadata.touch_modified();
                    return Ok(());
                }
                FsNode::Dir { .. } => return Err(VfsError::IsADirectory(normalized)),
            }
        }

        if parent_meta.permissions.readonly {
            return Err(VfsError::ReadOnly(parent.to_string()));
        }

        let mut perms = Permissions::default();
        if file_name.starts_with('.') {
            perms.hidden = true;
        }
        children.insert(
            file_name.to_string(),
            FsNode::File {
                content: content.to_string(),
                metadata: NodeMetadata::new("usuario", perms),
            },
        );
        parent_meta.touch_modified();
        Ok(())
    }

    /// Coleta recursivamente todos os caminhos de arquivos abaixo de `root_dir`,
    /// ignorando `/sys/quarantine` e `/sys/av_defs.json` para evitar falsos positivos.
    pub fn collect_file_paths(&self, root_dir: &str) -> Vec<String> {
        let normalized = Self::normalize_path("/", root_dir);
        let mut out = Vec::new();
        if let Some(node) = self.get_node(&normalized) {
            Self::collect_recursive(&normalized, node, &mut out);
        }
        out
    }

    fn collect_recursive(current_path: &str, node: &FsNode, out: &mut Vec<String>) {
        if current_path == "/sys/quarantine" || current_path == "/sys/av_defs.json" {
            return;
        }
        match node {
            FsNode::File { .. } => out.push(current_path.to_string()),
            FsNode::Dir { children, .. } => {
                for (name, child) in children {
                    let child_path = if current_path == "/" {
                        format!("/{name}")
                    } else {
                        format!("{current_path}/{name}")
                    };
                    Self::collect_recursive(&child_path, child, out);
                }
            }
        }
    }

    /// Remoção privilegiada do kernel (ex: limpar ou restaurar arquivos de `/sys/quarantine/`).
    pub fn delete_system_file(&mut self, path: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let (parent, name) = Self::split_parent_and_name(&normalized)?;
        let Some(FsNode::Dir { children, .. }) = self.get_node_mut(parent) else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };
        children
            .remove(name)
            .ok_or_else(|| VfsError::NotFound(normalized))?;
        Ok(())
    }

    /// Escrita privilegiada do kernel (ex: salvar `/sys/appearance.json` em diretório readonly).
    pub fn write_system_file(&mut self, path: &str, content: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let (parent, file_name) = Self::split_parent_and_name(&normalized)?;
        let Some(FsNode::Dir { children, .. }) = self.get_node_mut(parent) else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };
        if let Some(FsNode::File {
            content: existing,
            metadata,
        }) = children.get_mut(file_name)
        {
            *existing = content.to_string();
            metadata.touch_modified();
        } else {
            children.insert(
                file_name.to_string(),
                FsNode::File {
                    content: content.to_string(),
                    metadata: NodeMetadata::new("root", Permissions::read_only()),
                },
            );
        }
        Ok(())
    }

    pub fn create_dir(&mut self, path: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        if normalized == "/" {
            return Err(VfsError::ReadOnly("/".to_string()));
        }
        let (parent, name) = Self::split_parent_and_name(&normalized)?;

        let Some(parent_node) = self.get_node_mut(parent) else {
            return Err(VfsError::NotFound(parent.to_string()));
        };
        let FsNode::Dir {
            children,
            metadata: parent_meta,
        } = parent_node
        else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };

        if parent_meta.permissions.readonly {
            return Err(VfsError::ReadOnly(parent.to_string()));
        }
        if children.contains_key(name) {
            return Err(VfsError::InvalidPath(format!("Ja existe: {normalized}")));
        }

        let mut perms = Permissions::default();
        if name.starts_with('.') {
            perms.hidden = true;
        }
        children.insert(
            name.to_string(),
            FsNode::Dir {
                children: BTreeMap::new(),
                metadata: NodeMetadata::new("usuario", perms),
            },
        );
        parent_meta.touch_modified();
        Ok(())
    }

    pub fn delete(&mut self, path: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        if normalized == "/" {
            return Err(VfsError::ReadOnly("/".to_string()));
        }
        let (parent, name) = Self::split_parent_and_name(&normalized)?;

        let Some(parent_node) = self.get_node_mut(parent) else {
            return Err(VfsError::NotFound(parent.to_string()));
        };
        let FsNode::Dir {
            children,
            metadata: parent_meta,
        } = parent_node
        else {
            return Err(VfsError::NotADirectory(parent.to_string()));
        };

        if parent_meta.permissions.readonly {
            return Err(VfsError::ReadOnly(normalized));
        }

        let Some(target) = children.get(name) else {
            return Err(VfsError::NotFound(normalized));
        };

        if target.metadata().permissions.locked {
            return Err(VfsError::Locked {
                path: normalized,
                hint: target.metadata().permissions.lock_hint.clone(),
            });
        }
        if target.metadata().permissions.readonly {
            return Err(VfsError::ReadOnly(normalized));
        }
        if let FsNode::Dir {
            children: sub_children,
            ..
        } = target
        {
            if !sub_children.is_empty() {
                return Err(VfsError::DirectoryNotEmpty(normalized));
            }
        }

        children.remove(name);
        parent_meta.touch_modified();
        Ok(())
    }

    /// Tenta desbloquear um nó travado usando a senha fornecida.
    pub fn unlock(&mut self, path: &str, password: &str) -> Result<(), VfsError> {
        let normalized = Self::normalize_path("/", path);
        let Some(node) = self.get_node_mut(&normalized) else {
            return Err(VfsError::NotFound(normalized));
        };

        let meta = node.metadata_mut();
        if !meta.permissions.locked {
            return Ok(());
        }

        match meta.permissions.unlock_key.as_deref() {
            Some(expected) if expected == password => {
                meta.permissions.locked = false;
                meta.touch_modified();
                Ok(())
            }
            _ => Err(VfsError::WrongPassword(normalized)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_structure_and_hidden_secret_permissions() {
        let mut vfs = VirtualFileSystem::new();
        assert!(vfs.exists_dir("/bin"));
        assert!(vfs.exists_dir("/home/usuario"));
        assert!(vfs.exists_dir("/sys"));
        assert!(vfs.exists_dir("/docs"));

        // Sem include_hidden, /sys/.segredo não aparece
        let visible_sys = vfs.list_dir("/sys", false).unwrap();
        assert!(!visible_sys.iter().any(|e| e.name == ".segredo"));

        // Com include_hidden, /sys/.segredo aparece
        let all_sys = vfs.list_dir("/sys", true).unwrap();
        assert!(all_sys.iter().any(|e| e.name == ".segredo"));

        // Leitura direta deve ser bloqueada
        assert!(matches!(
            vfs.read_file("/sys/.segredo"),
            Err(VfsError::Locked { .. })
        ));

        // Escrita em arquivo readonly deve falhar
        assert!(matches!(
            vfs.write_file("/sys/bigos.conf", "hacked"),
            Err(VfsError::ReadOnly(_))
        ));

        // mkdir funciona em /home/usuario e falha em /sys (readonly)
        vfs.create_dir("/home/usuario/projetos").unwrap();
        assert!(vfs.exists_dir("/home/usuario/projetos"));
        assert!(matches!(
            vfs.create_dir("/sys/invasao"),
            Err(VfsError::ReadOnly(_))
        ));
    }

    #[test]
    fn unlock_and_json_roundtrip() {
        let mut vfs = VirtualFileSystem::new();

        // Senha errada falha
        assert!(matches!(
            vfs.unlock("/sys/.segredo", "errada"),
            Err(VfsError::WrongPassword(_))
        ));

        // Senha correta desbloqueia
        vfs.unlock("/sys/.segredo", "bigos95").unwrap();
        let secret = vfs.read_file("/sys/.segredo").unwrap();
        assert!(secret.contains("ACESSO AUTORIZADO"));

        // Cria arquivo do usuário e testa round-trip JSON (Save/Load)
        vfs.write_file("/home/usuario/save_test.txt", "conteudo salvo")
            .unwrap();
        let json = vfs.to_json().unwrap();
        let restored = VirtualFileSystem::from_json(&json).unwrap();

        assert_eq!(
            restored.read_file("/home/usuario/save_test.txt").unwrap(),
            "conteudo salvo"
        );
        assert!(restored
            .read_file("/sys/.segredo")
            .unwrap()
            .contains("ACESSO AUTORIZADO"));
    }
}
