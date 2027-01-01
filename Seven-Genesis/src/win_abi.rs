//! Contratos x64 implementados no próprio Genesis.
//! A IAT recebe apenas pontes CPL3 para o serviço exato de cada contrato.
#![forbid(unsafe_code)]
use crate::{address::Space, image::Api};
type Check<T> = Result<T, &'static str>;

#[path = "win_env.rs"]
pub mod env;

const MODULES: &[&[u8]] = &[
    b"kernel32.dll",
    b"user32.dll",
    b"api-ms-win-core-processthreads-l1-1-0.dll",
    b"api-ms-win-core-heap-l1-1-0.dll",
    b"api-ms-win-core-profile-l1-1-0.dll",
    b"api-ms-win-core-sysinfo-l1-1-0.dll",
    b"api-ms-win-core-errorhandling-l1-1-0.dll",
    b"api-ms-win-core-debug-l1-1-0.dll",
    b"api-ms-win-core-processenvironment-l1-1-0.dll",
    b"api-ms-win-core-libraryloader-l1-1-0.dll",
];
pub const MAX_DLL: usize = MODULES.len();
pub fn module(dll: &[u8]) -> Check<usize> {
    MODULES
        .iter()
        .position(|name| name.eq_ignore_ascii_case(dll))
        .ok_or("Biblioteca Win64 indisponível")
}
pub fn resolve(index: usize, symbol: &[u8]) -> Check<Api> {
    use Api::*;
    // O contrato específico e KERNEL32 compartilham a implementação.
    // USER32 não reexporta serviços do núcleo e vice-versa.
    let (contract, api) = match symbol {
        b"MessageBoxA" => (1, Message),
        b"MessageBoxW" => (1, MessageW),
        b"ExitProcess" => (2, Exit),
        b"GetCurrentProcessId" => (2, Pid),
        b"GetCurrentThreadId" => (2, Tid),
        b"GetCurrentProcess" => (2, CurrentProcess),
        b"GetCurrentThread" => (2, CurrentThread),
        b"GetThreadId" => (2, ThreadId),
        b"GetProcessId" => (2, ProcessId),
        b"GetProcessHeap" => (3, GetProcessHeap),
        b"HeapAlloc" => (3, HeapAlloc),
        b"HeapFree" => (3, HeapFree),
        b"HeapReAlloc" => (3, HeapReAlloc),
        b"HeapSize" => (3, HeapSize),
        b"QueryPerformanceCounter" => (4, Performance),
        b"QueryPerformanceFrequency" => (4, Frequency),
        b"GetSystemTimeAsFileTime" => (5, FileTime),
        b"GetTickCount" => (5, Ticks32),
        b"GetTickCount64" => (5, Ticks64),
        b"GetLastError" => (6, GetError),
        b"SetLastError" => (6, SetError),
        b"OutputDebugStringA" => (7, Debug),
        b"OutputDebugStringW" => (7, DebugW),
        b"GetEnvironmentVariableA" => (8, EnvGetA),
        b"GetEnvironmentVariableW" => (8, EnvGetW),
        b"SetEnvironmentVariableA" => (8, EnvSetA),
        b"SetEnvironmentVariableW" => (8, EnvSetW),
        b"ExpandEnvironmentStringsA" => (8, EnvExpandA),
        b"ExpandEnvironmentStringsW" => (8, EnvExpandW),
        b"GetCommandLineA" => (8, CmdA),
        b"GetCommandLineW" => (8, CmdW),
        b"GetModuleHandleA" => (9, ModuleA),
        b"GetModuleHandleW" => (9, ModuleW),
        b"GetModuleFileNameA" => (9, FileNameA),
        b"GetModuleFileNameW" => (9, FileNameW),
        b"WriteConsoleA" => (0, ConsoleA),
        b"WriteConsoleW" => (0, ConsoleW),
        b"GetStdHandle" => (0, Handle),
        b"WriteFile" => (0, Write),
        _ => return Err("funcao PE indisponivel"),
    };
    if index == contract || (index == 0 && contract != 1) {
        Ok(api)
    } else {
        Err("Função incompatível com a biblioteca")
    }
}

const PROCESS: u64 = u64::MAX;
const THREAD: u64 = u64::MAX - 1;
fn thread_id(pid: u32) -> u64 {
    u64::from((pid ^ 0x8000_0000).max(1))
}
fn milliseconds() -> u64 {
    #[cfg(not(test))]
    {
        crate::timer::millis() as u64
    }
    #[cfg(test)]
    {
        0x100000004
    }
}
fn filetime(seconds: u64) -> Check<u64> {
    // Época do FILETIME em 1601, intervalos de 100 ns.
    seconds
        .checked_add(11_644_473_600)
        .and_then(|s| s.checked_mul(10_000_000))
        .ok_or("Data fora dos limites do Windows")
}
pub fn system(memory: &mut Space, pid: u32, last_error: &mut u32, api: u64, a: u64) -> Check<u64> {
    use Api::*;
    let tid = thread_id(pid);
    match api {
        n if n == CurrentProcess as u64 => Ok(PROCESS),
        n if n == CurrentThread as u64 => Ok(THREAD),
        n if n == Tid as u64 => Ok(tid),
        n if n == ProcessId as u64 && a == PROCESS => Ok(pid.into()),
        n if n == ThreadId as u64 && a == THREAD => Ok(tid),
        n if n == ProcessId as u64 || n == ThreadId as u64 => {
            *last_error = 6;
            Ok(0)
        }
        n if n == Ticks32 as u64 => Ok(milliseconds() & 0xffff_ffff),
        n if n == Ticks64 as u64 => Ok(milliseconds()),
        n if n == Frequency as u64 || n == Performance as u64 => {
            let value = if n == Frequency as u64 {
                1000
            } else {
                milliseconds()
            };
            if memory.store(a, &value.to_le_bytes()).is_err() {
                *last_error = 998;
                Ok(0)
            } else {
                Ok(1)
            }
        }
        n if n == FileTime as u64 => {
            let seconds = crate::clock::unix_time().ok_or("Horário UTC indisponível")?;
            memory.store(a, &filetime(seconds)?.to_le_bytes())?;
            Ok(0)
        }
        _ => Err("Chamada Win64 indisponivel"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::WIN_BASE;
    #[test]
    fn conjuntos_somente_por_nome_e_contrato() {
        assert_eq!(module(b"kErnel32.DLL"), Ok(0));
        for name in [
            b"C:\\kernel32.dll".as_slice(),
            b"ntoskrnl.exe",
            b"api-ms-win-core-heap-l1-1-2.dll",
        ] {
            assert!(module(name).is_err());
        }
        assert!(resolve(1, b"ExitProcess").is_err());
        assert!(resolve(0, b"MessageBoxW").is_err());
        assert!(resolve(0, b"exitprocess").is_err());
        for (i, s) in [
            (2, b"GetProcessId".as_slice()),
            (3, b"HeapFree"),
            (4, b"QueryPerformanceCounter"),
            (5, b"GetTickCount64"),
            (6, b"SetLastError"),
            (7, b"OutputDebugStringA"),
            (8, b"GetCommandLineW"),
            (9, b"GetModuleHandleA"),
        ] {
            for j in 0..MAX_DLL {
                assert_eq!(resolve(j, s).is_ok(), j == 0 || j == i);
            }
        }
    }
    #[test]
    fn relogios_limites_e_identificadores_da_tarefa() {
        let mut space = Space::create().unwrap();
        let plan = crate::pe_loader::parse(include_bytes!("../tests/windows/normal.exe")).unwrap();
        let dst = space.load(&plan).unwrap() - 8;
        let mut err = 0;
        for (api, param, expected) in [
            (Api::CurrentProcess, 0, PROCESS),
            (Api::CurrentThread, 0, THREAD),
            (Api::ProcessId, PROCESS, 15),
            (Api::ThreadId, THREAD, 0x8000000f),
            (Api::Ticks32, 0, 4),
            (Api::Ticks64, 0, 0x100000004),
            (Api::ProcessId, THREAD, 0),
            (Api::ThreadId, PROCESS, 0),
        ] {
            assert_eq!(
                system(&mut space, 15, &mut err, api as u64, param),
                Ok(expected)
            );
        }
        assert_eq!(err, 6);
        for (api, val) in [(Api::Frequency, 1000u64), (Api::Performance, 0x100000004)] {
            assert_eq!(system(&mut space, 15, &mut err, api as u64, dst), Ok(1));
            assert_eq!(space.read(dst, 8).unwrap(), val.to_le_bytes());
            assert_eq!(
                system(&mut space, 15, &mut err, api as u64, plan.entry),
                Ok(0)
            );
            assert_eq!(err, 998);
        }
        assert_eq!(filetime(0), Ok(116444736000000000));
        assert!(filetime(u64::MAX).is_err());
        assert!(system(&mut space, 15, &mut err, WIN_BASE, 0).is_err());
    }
}
