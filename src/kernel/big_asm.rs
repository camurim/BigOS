use std::collections::HashMap;

/// Limite máximo de ciclos por execução para evitar travamentos por loop infinito.
pub const MAX_CYCLES: usize = 500;
pub const INFINITE_LOOP_ERROR: &str =
    "TIMEOUT DE CICLO: Loop infinito detectado no chip Big86";

/// Origem de valor em instruções `MOV`, `ADD` e `SUB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcOperand {
    Acc,
    Dat,
    In,
    Imm(i32),
}

/// Destino de valor em `MOV`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DstOperand {
    Acc,
    Dat,
    Out,
}

/// Conjunto de instruções da arquitetura micro-assembly `Big86`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instruction {
    Mov(SrcOperand, DstOperand),
    Add(SrcOperand),
    Sub(SrcOperand),
    Swp,
    Sav,
    Jmp(usize),
    Jez(usize),
    Jnz(usize),
    Jgz(usize),
    Jlz(usize),
    Nop,
}

/// Instrução compilada vinculada à linha original do editor (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledInstruction {
    pub op: Instruction,
    pub source_line: usize,
}

/// Programa `Big86` compilado e pronto para execução determinística.
#[derive(Debug, Clone)]
pub struct Big86Program {
    pub instructions: Vec<CompiledInstruction>,
}

impl Big86Program {
    /// Compila código-fonte BigASM resolvendo labels (`label:`) e ignorando comentários (`;`).
    pub fn compile(source: &str) -> Result<Self, String> {
        let mut labels: HashMap<String, usize> = HashMap::new();
        let mut raw_ops: Vec<(usize, Vec<String>)> = Vec::new();

        // 1ª passagem: remove comentários, coleta labels e instruções brutas
        for (idx, raw_line) in source.lines().enumerate() {
            let line_num = idx + 1;
            let without_comment = raw_line.split(';').next().unwrap_or("").trim();
            if without_comment.is_empty() {
                continue;
            }

            let mut rest = without_comment;
            while let Some(colon_pos) = rest.find(':') {
                let label_part = rest[..colon_pos].trim();
                if label_part.is_empty() || label_part.contains(char::is_whitespace) {
                    return Err(format!("Linha {line_num}: label invalida '{label_part}'."));
                }
                let key = label_part.to_lowercase();
                if labels.contains_key(&key) {
                    return Err(format!("Linha {line_num}: label duplicada '{label_part}'."));
                }
                labels.insert(key, raw_ops.len());
                rest = rest[colon_pos + 1..].trim();
            }

            if rest.is_empty() {
                continue;
            }

            let tokens: Vec<String> = rest
                .replace(',', " ")
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            if !tokens.is_empty() {
                raw_ops.push((line_num, tokens));
            }
        }

        // 2ª passagem: traduz tokens em `Instruction` resolvendo saltos para índices de PC
        let mut instructions = Vec::with_capacity(raw_ops.len());
        for (line_num, tokens) in raw_ops {
            let mnemonic = tokens[0].to_uppercase();
            let op = match mnemonic.as_str() {
                "MOV" => {
                    if tokens.len() != 3 {
                        return Err(format!(
                            "Linha {line_num}: MOV exige 2 operandos (ex: MOV IN ACC)."
                        ));
                    }
                    let src = parse_src(&tokens[1], line_num)?;
                    let dst = parse_dst(&tokens[2], line_num)?;
                    Instruction::Mov(src, dst)
                }
                "ADD" => {
                    if tokens.len() != 2 {
                        return Err(format!(
                            "Linha {line_num}: ADD exige 1 operando (ex: ADD DAT ou ADD 5)."
                        ));
                    }
                    Instruction::Add(parse_src(&tokens[1], line_num)?)
                }
                "SUB" => {
                    if tokens.len() != 2 {
                        return Err(format!(
                            "Linha {line_num}: SUB exige 1 operando (ex: SUB 1 ou SUB DAT)."
                        ));
                    }
                    Instruction::Sub(parse_src(&tokens[1], line_num)?)
                }
                "SWP" => {
                    if tokens.len() != 1 {
                        return Err(format!("Linha {line_num}: SWP nao aceita operandos."));
                    }
                    Instruction::Swp
                }
                "SAV" => {
                    if tokens.len() != 1 {
                        return Err(format!("Linha {line_num}: SAV nao aceita operandos."));
                    }
                    Instruction::Sav
                }
                "NOP" => {
                    if tokens.len() != 1 {
                        return Err(format!("Linha {line_num}: NOP nao aceita operandos."));
                    }
                    Instruction::Nop
                }
                "JMP" | "JEZ" | "JNZ" | "JGZ" | "JLZ" => {
                    if tokens.len() != 2 {
                        return Err(format!(
                            "Linha {line_num}: {mnemonic} exige uma label de destino."
                        ));
                    }
                    let target_key = tokens[1].to_lowercase();
                    let Some(&target_pc) = labels.get(&target_key) else {
                        return Err(format!(
                            "Linha {line_num}: label '{}' nao encontrada.",
                            tokens[1]
                        ));
                    };
                    match mnemonic.as_str() {
                        "JMP" => Instruction::Jmp(target_pc),
                        "JEZ" => Instruction::Jez(target_pc),
                        "JNZ" => Instruction::Jnz(target_pc),
                        "JGZ" => Instruction::Jgz(target_pc),
                        _ => Instruction::Jlz(target_pc),
                    }
                }
                other => {
                    return Err(format!(
                        "Linha {line_num}: instrucao desconhecida '{other}'."
                    ));
                }
            };

            instructions.push(CompiledInstruction {
                op,
                source_line: line_num,
            });
        }

        Ok(Self { instructions })
    }

    pub fn code_lines(&self) -> usize {
        self.instructions.len()
    }
}

fn parse_src(token: &str, line_num: usize) -> Result<SrcOperand, String> {
    match token.to_uppercase().as_str() {
        "ACC" => Ok(SrcOperand::Acc),
        "DAT" => Ok(SrcOperand::Dat),
        "IN" => Ok(SrcOperand::In),
        _ => token.parse::<i32>().map(SrcOperand::Imm).map_err(|_| {
            format!("Linha {line_num}: operando de origem invalido '{token}' (use ACC, DAT, IN ou inteiro).")
        }),
    }
}

fn parse_dst(token: &str, line_num: usize) -> Result<DstOperand, String> {
    match token.to_uppercase().as_str() {
        "ACC" => Ok(DstOperand::Acc),
        "DAT" => Ok(DstOperand::Dat),
        "OUT" => Ok(DstOperand::Out),
        _ => Err(format!(
            "Linha {line_num}: destino invalido '{token}' (use ACC, DAT ou OUT)."
        )),
    }
}

/// Resultado de um passo (`step`) ou execução completa na VM `Big86`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Running,
    Halted,
    Error(String),
}

/// Máquina virtual determinística do microcontrolador `Big86`.
#[derive(Debug, Clone)]
pub struct Big86Vm {
    pub program: Big86Program,
    pub acc: i32,
    pub dat: i32,
    pub pc: usize,
    pub input_queue: Vec<i32>,
    pub input_cursor: usize,
    pub output: Vec<i32>,
    pub cycles: usize,
    pub halted: bool,
    pub last_error: Option<String>,
}

impl Big86Vm {
    pub fn new(program: Big86Program, input_stream: Vec<i32>) -> Self {
        let halted = program.instructions.is_empty();
        Self {
            program,
            acc: 0,
            dat: 0,
            pc: 0,
            input_queue: input_stream,
            input_cursor: 0,
            output: Vec::new(),
            cycles: 0,
            halted,
            last_error: None,
        }
    }

    /// Retorna o número da linha (1-based) da próxima instrução a ser executada.
    pub fn current_source_line(&self) -> Option<usize> {
        if self.halted {
            return None;
        }
        self.program.instructions.get(self.pc).map(|i| i.source_line)
    }

    /// Próximo valor pendente na fila `IN`, se houver.
    pub fn peek_input(&self) -> Option<i32> {
        self.input_queue.get(self.input_cursor).copied()
    }

    /// Executa exatamente 1 ciclo de instrução da VM `Big86`.
    pub fn step(&mut self) -> StepOutcome {
        if let Some(err) = &self.last_error {
            return StepOutcome::Error(err.clone());
        }
        if self.halted {
            return StepOutcome::Halted;
        }
        if self.pc >= self.program.instructions.len() {
            self.halted = true;
            return StepOutcome::Halted;
        }
        if self.cycles >= MAX_CYCLES {
            let msg = INFINITE_LOOP_ERROR.to_string();
            self.halted = true;
            self.last_error = Some(msg.clone());
            return StepOutcome::Error(msg);
        }

        let op = self.program.instructions[self.pc].op.clone();
        self.cycles += 1;

        match op {
            Instruction::Mov(src, dst) => {
                let Some(val) = self.read_src(src) else {
                    self.halted = true;
                    return StepOutcome::Halted;
                };
                match dst {
                    DstOperand::Acc => self.acc = val,
                    DstOperand::Dat => self.dat = val,
                    DstOperand::Out => self.output.push(val),
                }
                self.pc += 1;
            }
            Instruction::Add(src) => {
                let Some(val) = self.read_src(src) else {
                    self.halted = true;
                    return StepOutcome::Halted;
                };
                self.acc = self.acc.saturating_add(val);
                self.pc += 1;
            }
            Instruction::Sub(src) => {
                let Some(val) = self.read_src(src) else {
                    self.halted = true;
                    return StepOutcome::Halted;
                };
                self.acc = self.acc.saturating_sub(val);
                self.pc += 1;
            }
            Instruction::Swp => {
                std::mem::swap(&mut self.acc, &mut self.dat);
                self.pc += 1;
            }
            Instruction::Sav => {
                self.dat = self.acc;
                self.pc += 1;
            }
            Instruction::Jmp(target) => {
                self.pc = target;
            }
            Instruction::Jez(target) => {
                self.pc = if self.acc == 0 { target } else { self.pc + 1 };
            }
            Instruction::Jnz(target) => {
                self.pc = if self.acc != 0 { target } else { self.pc + 1 };
            }
            Instruction::Jgz(target) => {
                self.pc = if self.acc > 0 { target } else { self.pc + 1 };
            }
            Instruction::Jlz(target) => {
                self.pc = if self.acc < 0 { target } else { self.pc + 1 };
            }
            Instruction::Nop => {
                self.pc += 1;
            }
        }

        if self.pc >= self.program.instructions.len() {
            self.halted = true;
            StepOutcome::Halted
        } else {
            StepOutcome::Running
        }
    }

    /// Executa o programa até finalizar ou atingir o limite de ciclos (`MAX_CYCLES`).
    pub fn run_to_completion(&mut self) -> StepOutcome {
        loop {
            match self.step() {
                StepOutcome::Running => continue,
                done => return done,
            }
        }
    }

    fn read_src(&mut self, src: SrcOperand) -> Option<i32> {
        match src {
            SrcOperand::Acc => Some(self.acc),
            SrcOperand::Dat => Some(self.dat),
            SrcOperand::Imm(v) => Some(v),
            SrcOperand::In => {
                if self.input_cursor < self.input_queue.len() {
                    let v = self.input_queue[self.input_cursor];
                    self.input_cursor += 1;
                    Some(v)
                } else {
                    None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::dev_challenges::DevChallengesRegistry;

    #[test]
    fn solves_challenge_01_filtro_modem() {
        let reg = DevChallengesRegistry::default_seeded();
        let ch = reg.get("asm_01_filtro_modem").unwrap();
        let code = r#"
            loop:
              MOV IN ACC
              JGZ pos
              JMP loop
            pos:
              SAV
              ADD DAT
              MOV ACC OUT
              JMP loop
        "#;
        let prog = Big86Program::compile(code).unwrap();
        assert_eq!(prog.code_lines(), 7);

        let mut vm = Big86Vm::new(prog, ch.input_stream.clone());
        assert_eq!(vm.run_to_completion(), StepOutcome::Halted);
        assert_eq!(vm.output, ch.expected_output);
    }

    #[test]
    fn solves_challenge_02_quebra_tranca() {
        let reg = DevChallengesRegistry::default_seeded();
        let ch = reg.get("asm_02_quebra_tranca").unwrap();
        let code = r#"
            loop:
              MOV IN ACC
              JEZ fim
              SAV
              MOV IN ACC
              ADD DAT
              MOV ACC OUT
              JMP loop
            fim:
              NOP
        "#;
        let prog = Big86Program::compile(code).unwrap();
        let mut vm = Big86Vm::new(prog, ch.input_stream.clone());
        assert_eq!(vm.run_to_completion(), StepOutcome::Halted);
        assert_eq!(vm.output, ch.expected_output);
    }

    #[test]
    fn detects_infinite_loop_at_max_cycles() {
        let code = "loop:\n  NOP\n  JMP loop\n";
        let prog = Big86Program::compile(code).unwrap();
        let mut vm = Big86Vm::new(prog, vec![]);
        assert_eq!(
            vm.run_to_completion(),
            StepOutcome::Error(INFINITE_LOOP_ERROR.to_string())
        );
        assert_eq!(vm.cycles, MAX_CYCLES);
    }
}
