//! Match Windows' TCP owner to the launched tree. Never send a signal by PID.
use std::{
    collections::HashMap,
    net::{SocketAddrV4, TcpStream},
    path::Path,
    process::Stdio,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};
use winsafe::{GetSystemDirectory, HPROCESS, HPROCESSLIST, co};

pub(super) enum State {
    Waiting,
    Owned(winsafe::guard::CloseHandleGuard<HPROCESS>),
    Busy,
}

pub(super) async fn owner(address: SocketAddrV4) -> Result<Option<u32>> {
    // Use the system binary even when PATH contains only the tool shims.
    // The remote endpoint of a listener is invariant across Windows locales.
    let mut child = Command::new(Path::new(&GetSystemDirectory()?).join("netstat.exe"))
        .args(["-ano", "-p", "tcp"])
        .creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("Cannot run Windows netstat to verify the Rojo listener.")?;
    let mut lines = BufReader::new(child.stdout.take().context("Missing netstat output.")?);
    let local = address.to_string();
    let mut bytes = Vec::new();
    let mut owner = None;
    while lines.read_until(b'\n', &mut bytes).await? != 0 {
        let line = String::from_utf8_lossy(&bytes);
        let mut fields = line.split_whitespace();
        if fields.next() == Some("TCP")
            && fields.next() == Some(local.as_str())
            && fields.next() == Some("0.0.0.0:0")
        {
            owner = Some(
                fields
                    .next_back()
                    .context("Missing listener owner.")?
                    .parse()?,
            );
        }
        bytes.clear();
    }
    ensure!(
        child.wait().await?.success(),
        "Windows netstat could not verify the Rojo listener."
    );
    Ok(owner)
}

pub(super) fn created(process: &HPROCESS) -> Result<u64> {
    let (time, ..) = process.GetProcessTimes()?;
    Ok((u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime))
}

pub(super) async fn probe(address: SocketAddrV4, leader: u32, launched: u64) -> Result<State> {
    let Some(pid) = owner(address).await? else {
        return Ok(State::Waiting);
    };
    let mut snapshot = HPROCESSLIST::CreateToolhelp32Snapshot(co::TH32CS::SNAPPROCESS, None)?;
    let mut parents = HashMap::new();
    for entry in snapshot.iter_processes() {
        let entry = entry?;
        parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
    }
    let mut current = pid;
    let mut handles = Vec::new();
    let mut born = u64::MAX;
    loop {
        let Some(parent) = parents.remove(&current) else {
            return Ok(State::Busy);
        };
        let Ok(process) = HPROCESS::OpenProcess(
            co::PROCESS::QUERY_LIMITED_INFORMATION | co::PROCESS::SYNCHRONIZE,
            false,
            current,
        ) else {
            return Ok(State::Busy);
        };
        let time = created(&process)?;
        if time > born || time < launched {
            return Ok(State::Busy);
        }
        born = time;
        handles.push(process);
        if current == leader || parent == leader {
            break;
        }
        current = parent;
    }
    // Keep the chain pinned and recheck the socket after probing it.
    if TcpStream::connect_timeout(&address.into(), Duration::from_millis(200)).is_ok()
        && owner(address).await? == Some(pid)
        && handles
            .iter()
            .all(|p| p.WaitForSingleObject(Some(0)) == Ok(co::WAIT::TIMEOUT))
    {
        return Ok(State::Owned(handles.swap_remove(0)));
    }
    Ok(State::Waiting)
}
