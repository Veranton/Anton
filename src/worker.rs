#[cfg(unix)]
fn main() -> anyhow::Result<()> {
    use std::io::Write;
    let limit = libc::rlimit {
        rlim_cur: 5,
        rlim_max: 5,
    };
    if unsafe { libc::setrlimit(libc::RLIMIT_CPU, &limit) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--verify-sandbox")) {
        return verify_sandbox();
    }
    use std::os::fd::FromRawFd;
    let pin = anton::definitions::PIN
        .filter(|_| std::env::args().nth(1).as_deref() != Some("--test-diagnostics"));
    let owned = if let Some(root) = pin {
        anyhow::ensure!(
            std::env::args().nth(1).as_deref() == Some("--definitions-fd")
                && unsafe { libc::fcntl(3, libc::F_GETFD) } >= 0,
            "no signed definitions descriptor"
        );
        Some(anton::definitions::read_pack(
            unsafe { std::fs::File::from_raw_fd(3) },
            root,
        )?)
    } else {
        None
    };
    let pack = owned
        .as_ref()
        .unwrap_or_else(|| anton_engine::diagnostic_pack());
    if std::env::args().any(|a| a == "--session") {
        // The broker installs its private control socket as standard input.
        let mut socket = unsafe { std::os::unix::net::UnixStream::from_raw_fd(0) };
        while let Some(file) = anton::local_service::receive_scan_handle(&socket)? {
            let finding = inspect_input(file, pack)?;
            let bytes = serde_json::to_vec(&finding)?;
            socket.write_all(&(bytes.len() as u32).to_be_bytes())?;
            socket.write_all(&bytes)?;
        }
    } else {
        let finding = inspect_input(std::io::stdin().lock(), pack)?;
        std::io::stdout().write_all(&serde_json::to_vec(&finding)?)?;
    }
    Ok(())
}

#[cfg(unix)]
fn verify_sandbox() -> anyhow::Result<()> {
    // The packaging test supplies existing broker-owned fixtures and an accepting local listener.
    use anyhow::Context;
    let mut args = std::env::args_os().skip(2);
    let readable = args.next().context("missing file probe")?;
    let writable = args.next().context("missing write probe")?;
    let address: std::net::SocketAddr = args
        .next()
        .context("missing network probe")?
        .to_string_lossy()
        .parse()?;
    for result in [
        std::fs::File::open(readable).map(drop),
        std::fs::OpenOptions::new()
            .write(true)
            .open(writable)
            .map(drop),
        std::net::TcpStream::connect_timeout(&address, std::time::Duration::from_secs(2)).map(drop),
    ] {
        match result {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => (),
            _ => anyhow::bail!("worker sandbox did not explicitly deny the operation"),
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("worker unavailable")
}

#[cfg(unix)]
fn inspect_input(
    source: impl std::io::Read,
    pack: &anton_engine::Pack,
) -> anyhow::Result<anton_engine::Finding> {
    use std::io::BufRead;
    #[cfg(all(feature = "sandboxed-archives", target_os = "macos"))]
    use std::io::Read;
    let mut input = std::io::BufReader::new(source);
    let header = input.fill_buf()?;
    let zip = header.starts_with(b"PK\x03\x04") || header.starts_with(b"PK\x05\x06");
    let macho = anton_engine::macho::recognized(header);
    if !zip && !macho {
        return Ok(anton_engine::inspect_with_pack(input, pack)?);
    }
    #[cfg(all(feature = "sandboxed-archives", target_os = "macos"))]
    if has_app_sandbox() {
        let mut bytes = Vec::new();
        input
            .by_ref()
            .take(anton_engine::archive::ARCHIVE_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() <= anton_engine::archive::ARCHIVE_LIMIT {
            if macho {
                let raw = anton_engine::inspect_with_pack(bytes.as_slice(), pack)?;
                return Ok(if anton_engine::macho::valid_command_tables(&bytes) {
                    raw
                } else {
                    incomplete_archive(raw, "macho_invalid")
                });
            }
            return Ok(anton_engine::archive::inspect_zip_with_pack(&bytes, pack)?);
        }
        let raw = anton_engine::inspect_with_pack(std::io::Cursor::new(bytes).chain(input), pack)?;
        return Ok(incomplete_archive(
            raw,
            if macho {
                "macho_size_limit"
            } else {
                "archive_limit"
            },
        ));
    }
    Ok(incomplete_archive(
        anton_engine::inspect_with_pack(input, pack)?,
        if macho {
            "macho_uninspected"
        } else {
            "archive_uninspected"
        },
    ))
}

#[cfg(unix)]
fn incomplete_archive(mut result: anton_engine::Finding, reason: &str) -> anton_engine::Finding {
    result.complete = false;
    if result.evidence.is_empty() {
        result.verdict = "unknown".into();
    }
    result.reason = Some(reason.into());
    result
}

#[cfg(all(feature = "sandboxed-archives", target_os = "macos"))]
fn has_app_sandbox() -> bool {
    use std::ffi::{c_char, c_void};
    type Ref = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
        fn CFRelease(value: Ref);
        static kCFBooleanTrue: Ref;
    }
    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn SecTaskCreateFromSelf(allocator: Ref) -> Ref;
        fn SecTaskCopyValueForEntitlement(task: Ref, key: Ref, error: *mut Ref) -> Ref;
    }
    // Read our own signed entitlement before enabling the ZIP parser.
    unsafe {
        let task = SecTaskCreateFromSelf(std::ptr::null());
        if task.is_null() {
            return false;
        }
        let key = CFStringCreateWithCString(
            std::ptr::null(),
            c"com.apple.security.app-sandbox".as_ptr(),
            0x08000100,
        );
        if key.is_null() {
            CFRelease(task);
            return false;
        }
        let value = SecTaskCopyValueForEntitlement(task, key, std::ptr::null_mut());
        let enabled = !value.is_null() && value == kCFBooleanTrue;
        if !value.is_null() {
            CFRelease(value);
        }
        CFRelease(key);
        CFRelease(task);
        enabled
    }
}
