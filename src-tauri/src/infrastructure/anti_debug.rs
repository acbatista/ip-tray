//! Anti-debug protection — Camada 1 de segurança.
//!
//! Detecta a presença de um debugger attached ao processo e encerra
//! imediatamente se um for encontrado, impedindo inspeção de memória
//! em runtime (dump de credenciais, tokens OAuth, etc.).
//!
//! # Estratégia por plataforma
//!
//! | Plataforma | Mecanismo                                           |
//! |------------|-----------------------------------------------------|
//! | macOS      | `sysctl(KERN_PROC_PID)` → flag `P_TRACED`           |
//! | Windows    | `IsDebuggerPresent()` + `CheckRemoteDebuggerPresent`|
//! | Linux      | `/proc/self/status` → campo `TracerPid`             |
//!
//! # Watchdog
//!
//! Um thread dedicado verifica a cada intervalo não-determinístico
//! (500–1500 ms) para dificultar ataques de timing onde o atacante
//! tenta fazer attach após a verificação inicial.
//!
//! O encerramento usa `SIGKILL` (Unix) / `TerminateProcess` (Windows)
//! para evitar geração de core dump e impedir interception pelo processo.

use std::time::Duration;

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

/// Aborta a compilação em modo debug (`cargo tauri dev`, `cargo run`).
///
/// Chamada em compile-time via `debug_assertions` — sem custo em release.
pub fn require_release_build() {
    #[cfg(debug_assertions)]
    {
        eprintln!(
            "[ip-tray] Esta aplicação não pode ser executada em modo debug.\n\
             Use `cargo tauri build` para gerar um build de release."
        );
        std::process::exit(1);
    }
}

/// Retorna `true` se um debugger estiver attached ao processo atual.
///
/// Realiza verificação via syscall nativa do SO — sem dependências externas
/// além de `libc` (Unix) ou WinAPI (Windows).
pub fn is_debugger_present() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos_debugger_check()
    }
    #[cfg(target_os = "windows")]
    {
        windows_debugger_check()
    }
    #[cfg(target_os = "linux")]
    {
        linux_debugger_check()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        false // plataforma não suportada — falha aberta
    }
}

/// Inicia o watchdog anti-debug em background.
///
/// Verifica imediatamente e depois a cada 500–1500 ms (intervalo aleatório).
/// Encerra o processo via `SIGKILL`/`TerminateProcess` se debugger detectado.
///
/// **Deve ser chamado antes de qualquer inicialização sensível** (`env_logger`,
/// Tauri setup, leitura de credenciais).
pub fn start_anti_debug_watchdog() {
    // Verificação imediata antes de spawnar o thread.
    if is_debugger_present() {
        log_and_terminate("Debugger detectado na inicialização");
    }

    std::thread::Builder::new()
        .name("anti-debug-watchdog".to_string())
        .spawn(|| loop {
            let interval_ms = 500u64 + (monotonic_nanos() % 1000);
            std::thread::sleep(Duration::from_millis(interval_ms));

            if is_debugger_present() {
                log_and_terminate("Debugger detectado em runtime");
            }
        })
        .expect("failed to spawn anti-debug watchdog thread");
}

// ---------------------------------------------------------------------------
// Encerramento seguro
// ---------------------------------------------------------------------------

fn log_and_terminate(reason: &str) -> ! {
    // eprintln antes do kill para registrar no stderr/journal do SO.
    eprintln!("[ip-tray] {reason}. Encerrando.");
    secure_kill()
}

/// Encerra o processo sem gerar core dump e sem possibilidade de interceptação.
fn secure_kill() -> ! {
    #[cfg(unix)]
    unsafe {
        // SIGKILL não pode ser capturado, bloqueado ou ignorado pelo processo.
        libc::kill(libc::getpid(), libc::SIGKILL);
    }

    #[cfg(windows)]
    unsafe {
        // TerminateProcess é imediato — sem execução de destructors ou handlers.
        extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn TerminateProcess(h_process: *mut std::ffi::c_void, exit_code: u32) -> i32;
        }
        TerminateProcess(GetCurrentProcess(), 1);
    }

    // Fallback para plataformas não cobertas (nunca deve chegar aqui).
    std::process::abort()
}

// ---------------------------------------------------------------------------
// Gerador de entropia mínima para intervalos não-determinísticos
// ---------------------------------------------------------------------------

/// Retorna nanosegundos monotônicos como fonte de pseudo-aleatoriedade barata.
/// Não é criptograficamente seguro — serve apenas para variar os intervalos.
fn monotonic_nanos() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64
}

// ---------------------------------------------------------------------------
// macOS — sysctl(KERN_PROC_PID) + flag P_TRACED
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn macos_debugger_check() -> bool {
    use std::mem;

    // kinfo_proc é 648 bytes no macOS arm64/x86_64.
    // Definimos apenas o campo que nos interessa (p_flag @ offset 32).
    #[repr(C)]
    struct KinfoProc {
        _kp_eproc_padding: [u8; 32],
        p_flag: i32,
        _rest: [u8; 612],
    }

    // P_TRACED: processo está sendo tracado por um debugger.
    const P_TRACED: i32 = 0x0000_0800;
    const CTL_KERN: libc::c_int = 1;
    const KERN_PROC: libc::c_int = 14;
    const KERN_PROC_PID: libc::c_int = 1;

    unsafe {
        let mut info: KinfoProc = mem::zeroed();
        let mut size = mem::size_of::<KinfoProc>();
        let pid = libc::getpid();
        let mut mib: [libc::c_int; 4] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid];

        let ret = libc::sysctl(
            mib.as_mut_ptr(),
            4,
            &mut info as *mut KinfoProc as *mut libc::c_void,
            &mut size,
            std::ptr::null_mut(),
            0,
        );

        ret == 0 && (info.p_flag & P_TRACED) != 0
    }
}

// ---------------------------------------------------------------------------
// Windows — IsDebuggerPresent + CheckRemoteDebuggerPresent
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
fn windows_debugger_check() -> bool {
    extern "system" {
        fn IsDebuggerPresent() -> i32;
        fn CheckRemoteDebuggerPresent(
            h_process: *mut std::ffi::c_void,
            pb_debugger_present: *mut i32,
        ) -> i32;
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
    }

    unsafe {
        // Verifica debugger local (WinDbg, x64dbg, VS Debugger).
        if IsDebuggerPresent() != 0 {
            return true;
        }

        // Verifica debugger remoto (attach de outro processo).
        let mut remote: i32 = 0;
        CheckRemoteDebuggerPresent(GetCurrentProcess(), &mut remote);
        remote != 0
    }
}

// ---------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_debugger_present_false_em_execucao_normal() {
        // Em execução normal de testes (sem debugger attached),
        // a função deve retornar false.
        // Se este teste for executado com um debugger (ex: rust-lldb),
        // pode retornar true — o que é o comportamento correto.
        assert!(!is_debugger_present());
    }
}

// ---------------------------------------------------------------------------
// Linux — /proc/self/status → TracerPid
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
fn linux_debugger_check() -> bool {
    use std::fs;

    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        // Se não consegue ler o arquivo, assume-se que não há debugger
        // (modo conservador — não abortar em ambientes restritos).
        return false;
    };

    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("TracerPid:") {
            // TracerPid != 0 significa que há um tracer (gdb, strace, etc.)
            return rest.trim().parse::<u32>().unwrap_or(0) != 0;
        }
    }

    false
}
