use std::{
    env, fmt,
    fs::OpenOptions,
    io::{self, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{self, Command, Stdio},
    time::SystemTime,
};

use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0},
    System::Threading::{
        CREATE_NO_WINDOW, GetExitCodeProcess, GetProcessId, INFINITE, OpenProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    },
};

const WATCH_EXIT: &str = "--watch-gallery-exit";

pub fn write(pid: u32, message: fmt::Arguments<'_>) {
    if let Ok(exe) = env::current_exe()
        && let Ok(mut file) = OpenOptions::new()
            .append(true)
            .create(true)
            .open(exe.with_file_name("example-crash.log"))
    {
        let _ = writeln!(file, "{:?} pid={pid} {message}", SystemTime::now());
    }
}

pub fn run_exit_watcher() -> bool {
    if env::args_os().nth(1).as_deref() != Some(WATCH_EXIT.as_ref()) {
        return false;
    }
    let process = HANDLE(io::stdin().as_raw_handle());
    // The launcher gives this process a real, queryable process handle as stdin.
    unsafe {
        let pid = GetProcessId(process);
        if pid != 0 && WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0 {
            let mut status = 0;
            match GetExitCodeProcess(process, &mut status) {
                Ok(()) if status != 0 => write(
                    pid,
                    format_args!("Windows exit status 0x{status:08X} ({status})"),
                ),
                Err(error) => write(
                    pid,
                    format_args!("Could not read gallery exit status: {error}"),
                ),
                _ => {}
            }
        }
    }
    true
}

pub fn start_exit_watcher() -> io::Result<()> {
    // Open before spawning so even an immediate exit cannot race a later PID lookup.
    let process = unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            process::id(),
        )?;
        OwnedHandle::from_raw_handle(handle.0)
    };
    Command::new(env::current_exe()?)
        .arg(WATCH_EXIT)
        .stdin(Stdio::from(process))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    Ok(())
}
