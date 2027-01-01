//! Um processo de console por vez, com interrupção de tempo e suspensão
//! de Win64 no pedido de diálogo. O fluxo de UI não roda no contexto CPL3.
use crate::{
    address::Space,
    console::Line,
    image::{Abi, Plan},
    privilege::{Context, SYSCALL, TICK},
    services::{Action, Console},
    win_driver::{Kind, Session},
};
type Check<T> = Result<T, &'static str>;
type Event = (i32, Line, Option<Line>);

struct Task {
    abi: Abi,
    pid: u32,
    cpu: Context,
    console: Console,
    calls: usize,
    ticks: usize,
    started: bool,
    dialog: bool,
    driver: Option<Session>,
}
#[derive(Default)]
pub struct Engine {
    memory: Option<Space>,
    task: Option<Task>,
    counter: u32,
}
impl Engine {
    pub fn start(
        &mut self,
        plan: &Plan<'_>,
        interactive: bool,
        name: &str,
        args: &str,
    ) -> Check<Event> {
        if plan.abi == Abi::WinDriver {
            return Err("Perfil Native reservado");
        }
        self.launch(plan, interactive, None, name, args)
    }
    pub fn driver(&mut self, kind: Kind) -> Check<u32> {
        let plan = crate::pe_loader::included_driver(kind)?;
        let (status, _, _) = self.launch(&plan, false, Some(Session::new(kind)), "", "")?;
        Ok(status as u32)
    }
    fn launch(
        &mut self,
        plan: &Plan<'_>,
        interactive: bool,
        driver: Option<Session>,
        name: &str,
        args: &str,
    ) -> Check<Event> {
        if self.task.is_some() {
            return Err("Confirme o dialogo antes de continuar");
        }
        if self.memory.is_none() {
            self.memory = Some(Space::create()?)
        }
        let mem = self.memory.as_mut().ok_or("Sem memoria")?;
        let sp = match mem.load_command(plan, name, args) {
            Ok(n) => n,
            Err(e) => {
                mem.clear();
                return Err(e);
            }
        };
        let mut cpu = Context::new(plan.entry, sp);
        if let Some(drv) = driver.as_ref() {
            let base = plan.segments[0]
                .as_ref()
                .ok_or("Cabeçalho ausente")?
                .address;
            let end = plan
                .segments
                .iter()
                .flatten()
                .map(|s| s.limit())
                .max()
                .unwrap_or(base);
            match drv.setup(mem, sp, plan.entry, base, (end - base) as u32) {
                Ok((obj, path)) => {
                    cpu.rcx = obj;
                    cpu.rdx = path;
                }
                Err(e) => {
                    mem.clear();
                    return Err(e);
                }
            }
        } else {
            self.counter = self.counter.wrapping_add(1).max(1);
            if plan.abi == Abi::Win64 {
                cpu.gs_base = match crate::win_abi::env::identify(mem, self.counter) {
                    Ok(teb) => teb,
                    Err(e) => {
                        mem.clear();
                        return Err(e);
                    }
                };
            }
        }
        self.task = Some(Task {
            abi: plan.abi,
            pid: self.counter,
            cpu,
            driver,
            console: Console::default(),
            calls: 0,
            ticks: 0,
            started: false,
            dialog: false,
        });
        self.advance(interactive)
    }
    pub fn resume(&mut self) -> Check<Event> {
        let task = self
            .task
            .as_mut()
            .filter(|p| p.dialog)
            .ok_or("Sem dialogo pendente")?;
        task.cpu.rax = 1;
        crate::log!("PROCESSO resposta=1 pid={}", task.pid);
        self.advance(false)
    }
    fn advance(&mut self, interactive: bool) -> Check<Event> {
        let mem = self.memory.as_mut().ok_or("Sem memoria")?;
        let task = self.task.as_mut().ok_or("Processo ausente")?;
        let result = task.execute(mem, interactive);
        if !matches!(result, Ok((_, _, Some(_)))) {
            self.task = None;
            mem.clear();
        }
        result
    }
}
impl Task {
    fn execute(&mut self, mem: &mut Space, interactive: bool) -> Check<Event> {
        let c = &mut self.cpu;
        loop {
            if self.ticks >= 50 || self.calls >= 512 {
                crate::log!(
                    "PROCESSO tempo esgotado pid={} ticks={} chamadas={}",
                    self.pid,
                    self.ticks,
                    self.calls
                );
                return Err("Tempo de execucao esgotado");
            }
            // Um único dono de Space. O mapeamento do módulo só existe na
            // raiz privada. O caminho de retorno volta à tabela do Genesis.
            unsafe { c.enter(mem.root())? }
            if !self.started {
                if self.driver.is_some() {
                    crate::log!("NATIVE DriverEntry cpl={}", c.cs & 3);
                } else {
                    let tag = if self.abi == Abi::Linux { "elf" } else { "exe" };
                    crate::log!("USUARIO {tag} cpl={} pid={}", c.cs & 3, self.pid);
                }
                self.started = true;
            }
            match c.vector {
                TICK => {
                    self.ticks += 1;
                    continue;
                }
                SYSCALL => self.calls += 1,
                v => {
                    crate::log!(
                        "PROCESSO falha vetor={v} pid={} codigo={}",
                        self.pid,
                        c.error
                    );
                    return Err(match v {
                        6 => "Instrucao invalida",
                        14 => "Acesso invalido a memoria",
                        0 => "Divisao invalida",
                        _ => "Falha no programa",
                    });
                }
            }
            let args = match self.abi {
                Abi::Linux => [c.rdi, c.rsi, c.rdx, c.r10, c.r8],
                Abi::Win64 | Abi::WinDriver => [c.r10, c.rdx, c.r8, c.r9, c.sp],
            };
            let outcome = if self.abi == Abi::Linux {
                let result = self.console.linux(
                    mem,
                    self.pid,
                    c.rax,
                    [c.rdi, c.rsi, c.rdx, c.r10, c.r8, c.r9],
                );
                c.fs_base = self.console.fs_base();
                result
            } else if let Some(driver) = &mut self.driver {
                driver.call(mem, c.rax, args, crate::compat::driver_info)?
            } else {
                self.console.call(mem, self.abi, self.pid, c.rax, args)?
            };
            match outcome {
                Action::Return(value) => c.rax = value,
                Action::Exit(status) => {
                    if self.driver.is_some() {
                        crate::log!(
                            "NATIVE retorno={:08x} chamadas={}",
                            status as u32,
                            self.calls
                        );
                        return Ok((status, Line::default(), None));
                    }
                    crate::log!(
                        "PROCESSO saida={status} pid={} chamadas={}",
                        self.pid,
                        self.calls
                    );
                    return Ok((status, self.console.line(), None));
                }
                Action::Dialog(title, text) => {
                    if self.dialog {
                        return Err("Dialogos repetidos fora do perfil");
                    }
                    self.dialog = true;
                    if interactive {
                        crate::log!("PROCESSO suspenso pid={}", self.pid);
                        return Ok((0, text, Some(title)));
                    }
                    c.rax = 1;
                }
            }
        }
    }
}
